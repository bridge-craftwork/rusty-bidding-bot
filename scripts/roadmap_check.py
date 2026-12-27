#!/usr/bin/env python3
"""Moved: the roadmap drift check now covers every project.

Master copy: ~/Library/Mobile Documents/com~apple~CloudDocs/Claude Roadmaps/tools/roadmap_check.py
Deployed:    ~/bin/roadmap-check (and ~/bin/rusty-roadmap-check, the same file)
"""
import os
import sys

os.execv(os.path.expanduser("~/bin/roadmap-check"), ["roadmap-check"] + sys.argv[1:])
