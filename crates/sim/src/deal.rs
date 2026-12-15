//! Dealing a position's script: rejection sampling with dealer3's engine.
//!
//! dealer3 deals a script from a seed as one stream: a master generator
//! gives deal i its own seed, and deal i is a pure function of that seed
//! (`dealer_core::generate_deal_from_seed`). The deals kept are the first
//! `n` in stream order that meet the condition. Two ways to deal it, chosen
//! by `Options::deal_chunk`, with the same answer:
//!
//! - **dealer3's own threads** (`deal_chunk` 0, `dealer_run::deal_script`):
//!   one run, each 1,024-deal batch built and tested across a fresh rayon
//!   pool, the seeds drawn and the results walked on one thread. Measured
//!   (2026-12-06, sim-qualification §3 item 1): at the acceptance of
//!   competitive and double spots (median 0.04%) it gains little from
//!   threads, and at 2 threads it was slower than at 1: a deal costs under
//!   a microsecond, so each batch is a millisecond of work handed off and
//!   gathered back.
//! - **chunks** (the default): the stream is cut into chunks of
//!   `deal_chunk` consecutive deals. A dispatcher hands chunks out in
//!   stream order (drawing their seeds from the one master generator, so
//!   chunk k is deals k·size .. (k+1)·size of the same stream); each thread
//!   runs one dealer3 run of its own, on one thread, over the chunks it is
//!   given (a streamed source, one chunk a batch), so the script is parsed
//!   once a thread and nothing is handed off per batch. The matches are
//!   gathered by chunk and read in stream order; a chunk past the one that
//!   completes `n` is not dealt. Deals, order and the `generated` count
//!   (the stream position of the n-th match) are the one stream's exactly,
//!   at any thread count and any chunk size.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use dealer_core::{Deal, FastDealConfig, FastDealGenerator};
use dealer_run::{DealStream, Deals, Phase, Produced, RunHost, RunOptions};

/// Deals in a chunk, by default: a few milliseconds of dealing, so a
/// thread's share of a hard position is many chunks and the last chunk in
/// flight when the sample is complete costs little.
pub const DEFAULT_CHUNK: usize = 4_096;

/// What dealing one batch came to.
pub struct Dealt {
    /// In stream order.
    pub deals: Vec<Deal>,
    /// Deals looked at: the stream position of the last deal kept, or the
    /// whole budget when the sample is thin.
    pub generated: usize,
}

/// One dealer3 stream, dealer3's own threads (the `dealer` binary's deals).
pub fn one_stream(
    script: &str,
    seed: u32,
    n: usize,
    max_generate: usize,
    threads: usize,
) -> Result<Dealt, String> {
    let dealt = dealer_run::deal_script(
        script,
        dealer_run::ScriptOptions {
            seed,
            produce: Some(n),
            max_generate: Some(max_generate),
            threads,
            ..Default::default()
        },
    )?;
    Ok(Dealt {
        deals: dealt.deals.into_iter().map(|(d, _)| d).collect(),
        generated: dealt.report.generated,
    })
}

/// The script's predeals, as `dealer_run::deal_script` reads them.
fn predeal(script: &str) -> Result<FastDealConfig, String> {
    use dealer_parser::Statement;
    let params = dealer_parser::ScriptParams::default();
    let pre = dealer_parser::preprocess_all(script, &params)?;
    let program = dealer_parser::parse_program(&pre).map_err(|e| format!("Parse error: {e}"))?;
    let mut predeal = FastDealConfig::new();
    for st in &program.statements {
        if let Statement::Predeal { position, cards } = st {
            predeal
                .predeal(*position, cards)
                .map_err(|e| format!("Predeal error: {e}"))?;
        }
    }
    Ok(predeal)
}

/// The dispatcher: the master generator and the next chunk to hand out.
struct Dispatch {
    generator: FastDealGenerator,
    next: usize,
}

/// What the threads share.
struct Shared {
    dispatch: Mutex<Dispatch>,
    size: usize,
    chunks: usize,
    budget: usize,
    /// The last chunk needed: the first whose matches, with those before
    /// it, reach n. Only ever lowered.
    cut: AtomicUsize,
    /// Each chunk's matches, by their index in the chunk.
    slots: Mutex<Vec<Option<Vec<(usize, Deal)>>>>,
    n: usize,
    config: FastDealConfig,
    predealt: bool,
}

impl Shared {
    /// The next chunk's number and seeds, or `None` when no more are needed.
    fn take(&self) -> Option<(usize, Vec<u64>)> {
        let mut d = self.dispatch.lock().unwrap();
        let k = d.next;
        if k >= self.chunks || k > self.cut.load(Ordering::SeqCst) {
            return None;
        }
        d.next += 1;
        let len = self.size.min(self.budget - k * self.size);
        Some((k, (0..len).map(|_| d.generator.next_seed()).collect()))
    }

    fn done(&self, k: usize, matches: Vec<(usize, Deal)>) {
        let mut slots = self.slots.lock().unwrap();
        slots[k] = Some(matches);
        let mut have = 0;
        for (j, slot) in slots.iter().enumerate() {
            let Some(m) = slot else { break };
            have += m.len();
            if have >= self.n {
                self.cut.fetch_min(j, Ordering::SeqCst);
                break;
            }
        }
    }
}

/// The chunk a thread is on: its number, its deals, and its matches so far.
struct Current {
    k: usize,
    deals: Vec<Deal>,
    read: usize,
    /// Where the search for the next match's index starts.
    cursor: usize,
    matches: Vec<(usize, Deal)>,
}

/// A thread's source: the chunks the dispatcher gives it, one after another.
struct Stream {
    shared: Arc<Shared>,
    current: Rc<RefCell<Option<Current>>>,
}

impl DealStream for Stream {
    fn next_deal(&mut self) -> Result<Option<dealer_run::run::SolvedDeal>, String> {
        let mut cur = self.current.borrow_mut();
        let exhausted = cur.as_ref().is_none_or(|c| c.read >= c.deals.len());
        if exhausted {
            // The run asks for the next chunk's first deal only after the
            // last chunk's batch was walked and `should_stop` recorded it.
            let Some((k, seeds)) = self.shared.take() else {
                return Ok(None);
            };
            let s = &self.shared;
            let deals = seeds
                .iter()
                .map(|&seed| {
                    if s.predealt {
                        dealer_core::generate_deal_from_seed(seed, &s.config)
                    } else {
                        dealer_core::generate_deal_from_seed_no_predeal(seed)
                    }
                })
                .collect();
            *cur = Some(Current {
                k,
                deals,
                read: 0,
                cursor: 0,
                matches: Vec::new(),
            });
        }
        let c = cur.as_mut().expect("a chunk in hand");
        c.read += 1;
        Ok(Some((c.deals[c.read - 1].clone(), Default::default())))
    }
    fn carries_tables(&self) -> bool {
        false
    }
    fn report(&self) -> dealer_run::deal_input::InputReport {
        Default::default()
    }
}

/// Takes each match with its index in the chunk, and hands a finished
/// chunk to the shared slots after its batch.
struct Host {
    shared: Arc<Shared>,
    current: Rc<RefCell<Option<Current>>>,
}

impl RunHost for Host {
    fn should_stop(&mut self, _: Phase, _: usize, _: usize, _: usize) -> bool {
        // A batch is one chunk: this one is walked.
        if let Some(c) = self.current.borrow_mut().as_mut() {
            if c.read >= c.deals.len() {
                let matches = std::mem::take(&mut c.matches);
                self.shared.done(c.k, matches);
                c.deals.clear();
                c.read = 0;
            }
        }
        false
    }
    fn produced(&mut self, p: &Produced) -> Result<(), String> {
        let mut cur = self.current.borrow_mut();
        let c = cur.as_mut().ok_or("a match with no chunk in hand")?;
        let at = (c.cursor..c.deals.len())
            .find(|&i| c.deals[i] == *p.deal)
            .ok_or("a match not in its chunk")?;
        c.cursor = at + 1;
        c.matches.push((at, p.deal.clone()));
        Ok(())
    }
}

/// One thread's run over the chunks it is given.
fn worker(script: &str, shared: &Arc<Shared>) -> Result<(), String> {
    let current = Rc::new(RefCell::new(None));
    let stream = Stream {
        shared: shared.clone(),
        current: current.clone(),
    };
    let mut host = Host {
        shared: shared.clone(),
        current,
    };
    dealer_run::run(
        script,
        RunOptions {
            seed: 0,
            produce: usize::MAX,
            max_generate: usize::MAX,
            deals: Deals::Streamed(Box::new(stream)),
            leveling: None,
            round_robin: false,
            threads: 1,
            // One chunk a batch: `should_stop` comes between chunks.
            batch: shared.size,
            params: Default::default(),
            vulnerability: dealer_core::Vulnerability::None,
        },
        &mut host,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// The first `n` matches of the stream from `seed`, dealt in chunks on
/// `pool`'s threads.
pub fn chunked(
    script: &str,
    seed: u32,
    n: usize,
    max_generate: usize,
    chunk_size: usize,
    pool: &rayon::ThreadPool,
    threads: usize,
) -> Result<Dealt, String> {
    let config = predeal(script)?;
    if n == 0 || max_generate == 0 {
        return Ok(Dealt {
            deals: Vec::new(),
            generated: 0,
        });
    }
    let size = chunk_size.max(1);
    let chunks = max_generate.div_ceil(size);
    let generator = FastDealGenerator::with_config(seed as u64, config.clone());
    let predealt = generator.has_predeal();
    let shared = Arc::new(Shared {
        predealt,
        dispatch: Mutex::new(Dispatch { generator, next: 0 }),
        size,
        chunks,
        budget: max_generate,
        cut: AtomicUsize::new(usize::MAX),
        slots: Mutex::new((0..chunks).map(|_| None).collect()),
        n,
        config,
    });
    let error: Mutex<Option<String>> = Mutex::new(None);
    let work = || {
        if let Err(e) = worker(script, &shared) {
            error.lock().unwrap().get_or_insert(e);
            // Nothing more to hand out.
            shared.cut.store(0, Ordering::SeqCst);
        }
    };
    if threads <= 1 {
        work();
    } else {
        pool.broadcast(|_| work());
    }
    if let Some(e) = error.into_inner().unwrap() {
        return Err(e);
    }
    let mut deals = Vec::with_capacity(n);
    let mut generated = max_generate;
    let slots = std::mem::take(&mut *shared.slots.lock().unwrap());
    for (k, slot) in slots.into_iter().enumerate() {
        let Some(matches) = slot else { break };
        for (i, d) in matches {
            deals.push(d);
            if deals.len() == n {
                generated = k * size + i + 1;
                return Ok(Dealt { deals, generated });
            }
        }
    }
    Ok(Dealt { deals, generated })
}
