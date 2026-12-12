//! The compiled form of a `.bid` module. It serializes to JSON (the IR that
//! the engine, the WASM build and other tools read).

use serde::{Deserialize, Serialize};

/// One `.bid` file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Source file, as given to the parser.
    pub file: String,
    /// The convention these are the rules for (`convention <id>`, rule
    /// language 2): the module is on when the card plays it, and a bare
    /// name on a `card` or `param` line is one of its treatments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub convention: Option<String>,
    /// Activation: every condition must hold on the card.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card: Vec<CardCond>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<Param>,
    /// The teaching skills the module implements (`skill <path>`):
    /// Bridge-Classroom's SkillPath strings. Documentation only: they do
    /// not change what the module does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<SkillRef>,
    /// What the module is (`kind convention|defence|system|judgement`):
    /// whether it belongs to the shared standard (a convention, or a
    /// defence to theirs, named by the card) or to this robot's own
    /// natural system and judgement. Documentation only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ModuleKind>,
    /// Named conditions (`define name(x) = <condition>`), usable in any
    /// module of the rule set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defines: Vec<Define>,
    /// Named auction patterns (`define auction nt2 = 2N (P) | ...`),
    /// usable at the start of any module's `after` alternative.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auctions: Vec<AuctionDef>,
    /// State the auction itself creates (`force game after ... when ...`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forces: Vec<Force>,
    /// Where our notrump system comes on (`systems on when ...`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<SystemsOn>,
    /// Where `we.compete` is in scope (`compete [name] [enforce] when ...`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub competes: Vec<CompeteScope>,
    /// What openings mean (rule language 4): the standard meanings
    /// (`standard opening 1C = natural`) and this module's overrides when
    /// it is active (`opening 1C = strong_club`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<OpeningDecl>,
    pub contexts: Vec<Context>,
}

/// `opening 1C = strong_club` (an override: while the module is active,
/// its side's 1♣ opening means that) or `standard opening 1C = natural`
/// (the opening's standard meaning, named; any module may hold the
/// table). An `after` pattern binds an opening only in its standard
/// meaning, unless it names one (`1C:strong_club`) or takes any (`any
/// 1x`); docs/BIDDING-MODEL.md 3.19.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpeningDecl {
    pub level: u8,
    pub strain: Strain,
    pub meaning: String,
    /// The standard meaning (`standard opening ...`), not an override.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub standard: bool,
    pub line: usize,
}

/// The `kind` header line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModuleKind {
    /// A convention the card switches or chooses: its meanings are the
    /// shared standard's (convention-card's field and convention IDs).
    Convention,
    /// Our answer to an opponents' convention (a defence to Multi).
    Defence,
    /// The natural system: openings, responses, rebids, game-forcing
    /// sequences; card treatments tune it, but every robot has its own.
    System,
    /// Judgement: fits, competing, penalty doubles, slam entry.
    Judgement,
}

impl ModuleKind {
    pub const ALL: [ModuleKind; 4] = [
        ModuleKind::Convention,
        ModuleKind::Defence,
        ModuleKind::System,
        ModuleKind::Judgement,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ModuleKind::Convention => "convention",
            ModuleKind::Defence => "defence",
            ModuleKind::System => "system",
            ModuleKind::Judgement => "judgement",
        }
    }

    pub fn parse(s: &str) -> Option<ModuleKind> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// `systems on when <condition>`: a natural notrump bid made where the
/// condition holds starts our notrump system at its level, whichever rule
/// made or explains it. The condition is judged once the call's meaning
/// is known (`shown.balanced` is what it showed), with `call` the call
/// being made and the auction as it stood before it. Patterns reach the
/// system with `systems 1N` / `systems 2N`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemsOn {
    pub when: Expr,
    pub line: usize,
}

/// `compete [<name>] [enforce] when <condition>`: where the condition
/// holds for the seat to call, `we.compete` is in scope
/// (docs/phase-b/we-compete.md §3.1): the engine evaluates the answer and,
/// when the scope is enforced (`enforce` here, or `tuning.compete.enforce`),
/// acts on it. The condition is public, judged on the auction alone. The
/// name labels the scope in traces and counts (a family: `balancing`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompeteScope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enforce: bool,
    pub when: Expr,
    pub line: usize,
}

/// `force game [after <pattern>] [when <condition>]`: a call made where
/// the pattern and condition hold puts the caller's side in a game force,
/// whichever rule made or explains it. `call` in the condition is the
/// call being made (`!call = P`, `call >= 3C`); the pattern matches the
/// auction before it, as a context's does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Force {
    /// `game` (the only level so far).
    pub level: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Vec<Vec<PatternCall>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub line: usize,
}

/// `define name[(x, y)] = <condition>`: a named condition (or value) any
/// rule in the rule set may use as `name` or `name(S)`. The engine
/// inlines it where it is used, with each parameter replaced by the
/// argument (a suit, a suit variable or `trump`). Card parameters in the
/// body are the defining module's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Define {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<String>,
    pub body: Expr,
    pub line: usize,
}

/// `define auction name = <pattern> | <pattern> [when <condition>]`, with
/// more alternatives on indented lines below: a named set of auctions
/// that an `after` alternative may start with (`after nt2`, `after nt2
/// 3C (P)`). Each line's `when` holds for the alternatives on that line:
/// a public condition, read with the defining module's card parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuctionDef {
    pub name: String,
    pub alts: Vec<AuctionAlt>,
    pub line: usize,
}

/// One alternative of a named auction pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuctionAlt {
    pub pattern: Vec<PatternCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub line: usize,
}

/// `skill <path>`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillRef {
    pub path: String,
    pub line: usize,
}

/// `card <path> [= value]`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardCond {
    pub path: String,
    /// Required value; absent means "is on".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Literal>,
    /// For a `convention` line written `default true`: the module is also on
    /// for a card that is silent on the convention, and off only when the
    /// card says it does not play it. The bidder's own choice for a silent
    /// card, as a parameter's default is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default_on: bool,
    pub line: usize,
}

/// `param <name> = <card path> [default <value>]`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Literal>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Literal {
    Bool(bool),
    Int(i64),
    Text(String),
}

/// An `after` and/or `when` context with the rules and contexts under it.
///
/// `after` holds the alternative patterns of one context: `after A | B`
/// matches when either does, which is how "systems on" is written (the
/// auction after our 1NT overcall is the auction after a 1NT opening).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Context {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Vec<Vec<PatternCall>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contexts: Vec<Context>,
    pub line: usize,
}

/// One call in an `after` pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternCall {
    /// True for the opponents' calls (written in parentheses).
    pub theirs: bool,
    pub call: CallSpec,
    /// Which meaning of an opening the call binds (rule language 4):
    /// none written, its standard meaning only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meaning: Option<CallMeaning>,
}

/// `1C:strong_club` or `any 1x` in a pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CallMeaning {
    /// The opening in this meaning, standard or an override.
    Named { name: String },
    /// The opening whatever it means.
    Any,
}

/// A call as written in a rule or pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CallSpec {
    Pass,
    Double,
    Redouble,
    /// `(*)`: any call (patterns only).
    Any,
    /// A named auction pattern (`define auction`) standing for the start
    /// of an `after` alternative (patterns only, and only first).
    Named {
        name: String,
    },
    /// `systems 2N`: our natural notrump at which our notrump system
    /// came on (a `systems on` declaration held when it was made), with
    /// any auction before it (patterns only, and only first).
    Systems {
        level: u8,
    },
    Bid {
        level: u8,
        strain: StrainSpec,
    },
    /// `cheapest(x)`, `jump(x)`, `raise`, `new_suit`.
    Relative {
        func: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arg: Option<String>,
    },
    /// `step(n skip 3N trump)` (rule language 5): the n-th cheapest legal
    /// bid, any strain, not counting the bids the rule reserves. A plain
    /// `step(n)` is a `Relative` (nothing reserved).
    Step {
        n: u8,
        skip: Vec<StepSkip>,
    },
}

/// What a skipping `step` passes over: a reserved call, or every bid in a
/// reserved strain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StepSkip {
    /// One call: `3N`, `4x` (a bound suit), `6{trump}`.
    Call { call: CallSpec },
    /// Every bid in a strain at any level: `trump`, `N`, `H`, a suit
    /// variable.
    Strain { strain: StrainSpec },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strain {
    C,
    D,
    H,
    S,
    N,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrainSpec {
    Lit(Strain),
    /// Suit variable: `M` (a major), `m` (a minor), `x` / `y` (any suit).
    Var(String),
    /// `{name}`: a state value or bound variable, e.g. `6{trump}`.
    Interp(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub call: CallSpec,
    pub explanation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<Alert>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub denies: Option<Expr>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<Assign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefer: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i64>,
    /// `priority <name>` (rule language 3): the priority is the value of
    /// the module's int param `name`, filled in per side when the system
    /// is built (`priority` is then that value).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority_param: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
    /// `converts X`: this call converts the caller's last double (or
    /// redouble) into another kind: partner forgets what it was read as
    /// and reads the hand by this call (a takeout double, then the
    /// doubler's own suit or notrump: a power double).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub converts: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The call does not name a place to play (a transfer, an ask, an
    /// answer): passing it out is always a mistake.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artificial: bool,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Alert {
    Alert {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        /// Explained after the auction instead of alerted at the time (a
        /// regulator's delayed alert, `alerts.toml`). A rule never says
        /// so: the engine sets it for a regulator that delays the call.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        delayed: bool,
    },
    Announce {
        text: String,
    },
}

/// `sets name=value`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assign {
    pub name: String,
    pub value: Expr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArithOp {
    Add,
    Sub,
}

/// One segment of a dotted path, with arguments if it is a call:
/// `we.keycards(t).max` is `we`, `keycards(t)`, `max`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<Expr>>,
}

/// Conditions and values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Expr {
    And {
        all: Vec<Expr>,
    },
    Or {
        any: Vec<Expr>,
    },
    Not {
        expr: Box<Expr>,
    },
    /// `maybe <cond>`: not ruled out, rather than known.
    Maybe {
        expr: Box<Expr>,
    },
    Cmp {
        cmp: CmpOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// `x = lo..hi`
    InRange {
        expr: Box<Expr>,
        lo: Box<Expr>,
        hi: Box<Expr>,
    },
    /// `x in 1|4`
    InSet {
        expr: Box<Expr>,
        values: Vec<i64>,
    },
    /// `we.trump is suit`, `x is not M`: a category (`suit`, `notrump`,
    /// `none`) or, for any other name, whether both name the same suit.
    Is {
        expr: Box<Expr>,
        what: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        not: bool,
    },
    /// `asked [kind]`: partner's pending question to me.
    Asked {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<Box<Expr>>,
    },
    /// `answered [kind]`: partner answered my question.
    Answered {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<Box<Expr>>,
    },
    /// `shape 5-4-x-x`, `shape 4333`
    Shape {
        pattern: String,
    },
    Arith {
        arith: ArithOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Neg {
        expr: Box<Expr>,
    },
    Int {
        value: i64,
    },
    /// A call used as a value: `partner.last = 5{t}`.
    Call {
        call: CallSpec,
    },
    /// A name or dotted path: `hcp`, `partner.hcp.min`, `tp(M)`.
    Path {
        path: Vec<Segment>,
    },
}
