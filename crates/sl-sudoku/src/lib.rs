//! DASHI/SLR exact-cover reference kernel. No uncharged spectral pruning.
//! Candidate order is (row, column, digit), all zero-based internally.
//! Input and witness boards use 0=blank, 1..=side for digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputError { UnsupportedOrder, WrongLength, InvalidDigit }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status { Unsatisfiable, Unique, Multiple, BudgetExhausted }

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Metrics {
    pub search_nodes: u64,
    pub forced: u64,
    pub branch_points: u64,
    pub branch_attempts: u64,
    pub clue_attempts: u64,
    pub constraint_scans: u64,
    pub candidate_scans: u64,
    pub support_updates: u64,
    pub removed: u64,
    pub restored: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub status: Status,
    pub witnesses: Vec<Vec<usize>>,
    pub metrics: Metrics,
}

#[derive(Debug)]
struct Topology {
    side: usize,
    cols: Vec<[usize; 4]>,
    rows: Vec<Vec<usize>>,
}

fn side_for(order: usize) -> Result<usize, InputError> {
    // Explicit engineering bound; the mathematics is not restricted to 81.
    if !(1..=9).contains(&order) { return Err(InputError::UnsupportedOrder); }
    Ok(order * order)
}

impl Topology {
    fn new(order: usize) -> Result<Self, InputError> {
        let side = side_for(order)?;
        let m = side * side;
        let mut cols = Vec::with_capacity(m * side);
        let mut rows = vec![Vec::with_capacity(side); 4 * m];
        for r in 0..side {
            for c in 0..side {
                for d in 0..side {
                    let b = (r / order) * order + c / order;
                    let q = [r * side + c, m + r * side + d,
                             2 * m + c * side + d, 3 * m + b * side + d];
                    let id = cols.len();
                    cols.push(q);
                    for k in q { rows[k].push(id); }
                }
            }
        }
        Ok(Self { side, cols, rows })
    }
}

fn validate(side: usize, clues: &[usize]) -> Result<(), InputError> {
    if clues.len() != side * side { return Err(InputError::WrongLength); }
    if clues.iter().any(|&d| d > side) { return Err(InputError::InvalidDigit); }
    Ok(())
}

/// Independent witness receiver: does not trust the incidence or search state.
pub fn verify(order: usize, clues: &[usize], board: &[usize]) -> bool {
    let Ok(n) = side_for(order) else { return false; };
    if validate(n, clues).is_err() || validate(n, board).is_err() ||
       board.contains(&0) { return false; }
    if clues.iter().zip(board).any(|(&c, &d)| c != 0 && c != d) { return false; }
    let mut row = vec![false; n * n];
    let mut col = row.clone();
    let mut bx = row.clone();
    for r in 0..n {
        for c in 0..n {
            let d = board[r*n+c]-1;
            let b = (r/order)*order+c/order;
            let (i,j,k) = (r*n+d,c*n+d,b*n+d);
            if row[i] || col[j] || bx[k] { return false; }
            row[i]=true; col[j]=true; bx[k]=true;
        }
    }
    true
}

#[derive(Clone, Copy)]
struct Checkpoint { trail: usize, selected: usize }

struct State<'a> {
    topo: &'a Topology,
    live: Vec<u64>,
    covered: Vec<bool>,
    count: Vec<usize>,
    selected: Vec<usize>,
    trail: Vec<usize>,
    metrics: Metrics,
}

enum Observation { Done, Contradiction, Fibre(usize) }

impl<'a> State<'a> {
    fn new(topo: &'a Topology) -> Self {
        let size = topo.cols.len();
        Self { topo, live: vec![u64::MAX; (size+63)/64],
            covered: vec![false; topo.rows.len()],
            count: topo.rows.iter().map(Vec::len).collect(),
            selected: vec![], trail: vec![], metrics: Metrics::default() }
    }
    fn live(&self, id: usize) -> bool {
        self.live[id/64] & (1u64 << (id%64)) != 0
    }
    fn mark(&mut self, id: usize, value: bool) {
        let bit = 1u64 << (id%64);
        if value { self.live[id/64] |= bit; }
        else { self.live[id/64] &= !bit; }
    }
    fn checkpoint(&self) -> Checkpoint {
        Checkpoint { trail: self.trail.len(), selected: self.selected.len() }
    }
    fn select(&mut self, id: usize) -> bool {
        if !self.live(id) { return false; }
        let columns = self.topo.cols[id];
        if columns.iter().any(|&q| self.covered[q]) { return false; }
        self.selected.push(id);
        for q in columns { self.covered[q] = true; }
        for q in columns {
            for i in 0..self.topo.rows[q].len() {
                let candidate = self.topo.rows[q][i];
                self.metrics.candidate_scans += 1;
                if self.live(candidate) {
                    self.mark(candidate, false);
                    self.trail.push(candidate);
                    self.metrics.removed += 1;
                    for k in self.topo.cols[candidate] {
                        self.count[k] -= 1;
                        self.metrics.support_updates += 1;
                    }
                }
            }
        }
        true
    }
    fn reopen(&mut self, cp: Checkpoint) {
        while self.selected.len() > cp.selected {
            let id = self.selected.pop().unwrap();
            for q in self.topo.cols[id] { self.covered[q] = false; }
        }
        while self.trail.len() > cp.trail {
            let id = self.trail.pop().unwrap();
            self.mark(id, true);
            self.metrics.restored += 1;
            for q in self.topo.cols[id] {
                self.count[q] += 1;
                self.metrics.support_updates += 1;
            }
        }
    }
    fn observe(&mut self) -> Observation {
        let mut best = None;
        for q in 0..self.count.len() {
            self.metrics.constraint_scans += 1;
            if self.covered[q] { continue; }
            if self.count[q] == 0 { return Observation::Contradiction; }
            if best.map_or(true, |p: usize| self.count[q] < self.count[p]) {
                best = Some(q);
            }
        }
        best.map_or(Observation::Done, Observation::Fibre)
    }
    fn alternatives(&mut self, q: usize) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.count[q]);
        for &id in &self.topo.rows[q] {
            self.metrics.candidate_scans += 1;
            if self.live(id) { out.push(id); }
        }
        assert_eq!(out.len(), self.count[q]);
        out
    }
    fn board(&self) -> Vec<usize> {
        let n = self.topo.side;
        let mut out = vec![0; n*n];
        for &id in &self.selected { out[id/n] = id%n+1; }
        out
    }
}

struct Frame { cp: Checkpoint, choices: Vec<usize>, next: usize }

fn next_branch(state: &mut State<'_>, stack: &mut Vec<Frame>) -> bool {
    while let Some(frame) = stack.last_mut() {
        state.reopen(frame.cp);
        if let Some(&candidate) = frame.choices.get(frame.next) {
            frame.next += 1;
            state.metrics.branch_attempts += 1;
            assert!(state.select(candidate));
            return true;
        }
        stack.pop();
    }
    false
}

/// Exhaustive deterministic minimum-support exact-cover search, stopped at two
/// witnesses or a search-node budget. BudgetExhausted is never an UNSAT claim.
/// Counters include contraction and rollback, but not all machine instructions.
pub fn solve(order: usize, clues: &[usize], node_budget: u64) -> Result<Report, InputError> {
    let n = side_for(order)?;
    validate(n, clues)?;
    let topo = Topology::new(order)?;
    let mut state = State::new(&topo);
    let mut witnesses = Vec::new();
    let mut stack = Vec::new();
    for (cell, &digit) in clues.iter().enumerate() {
        if digit == 0 { continue; }
        state.metrics.clue_attempts += 1;
        if !state.select(cell*n+digit-1) {
            return Ok(Report { status: Status::Unsatisfiable, witnesses, metrics: state.metrics });
        }
    }
    let status = loop {
        if state.metrics.search_nodes >= node_budget { break Status::BudgetExhausted; }
        state.metrics.search_nodes += 1;
        match state.observe() {
            Observation::Done => {
                let board = state.board();
                assert!(verify(order, clues, &board));
                witnesses.push(board);
                if witnesses.len() == 2 { break Status::Multiple; }
            }
            Observation::Contradiction => {}
            Observation::Fibre(q) => {
                let choices = state.alternatives(q);
                if choices.len() == 1 {
                    state.metrics.forced += 1;
                    assert!(state.select(choices[0]));
                    continue;
                }
                state.metrics.branch_points += 1;
                stack.push(Frame { cp: state.checkpoint(), choices, next: 0 });
            }
        }
        if !next_branch(&mut state, &mut stack) {
            break if witnesses.is_empty() { Status::Unsatisfiable } else { Status::Unique };
        }
    };
    Ok(Report { status, witnesses, metrics: state.metrics })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn digits(s: &str) -> Vec<usize> {
        s.bytes().map(|b| (b-b'0') as usize).collect()
    }
    #[test]
    fn topology_and_reopen() {
        for order in [1,2,3,4] {
            let t = Topology::new(order).unwrap();
            let n = t.side;
            assert_eq!(t.cols.len(), n*n*n);
            assert_eq!(t.rows.len(), 4*n*n);
            assert!(t.rows.iter().all(|r| r.len() == n));
            let mut s = State::new(&t);
            let cp = s.checkpoint();
            let before = (s.live.clone(), s.covered.clone(), s.count.clone());
            assert!(s.select(0));
            assert!(!s.select(0));
            s.reopen(cp);
            assert_eq!((s.live,s.covered,s.count), before);
            assert!(s.selected.is_empty() && s.trail.is_empty());
            assert_eq!(s.metrics.removed,s.metrics.restored);
        }
    }
    #[test]
    fn classic_unique() {
        let c = digits(concat!("530070000","600195000","098000060",
            "800060003","400803001","700020006","060000280","000419005","000080079"));
        let r = solve(3,&c,100_000).unwrap();
        assert_eq!(r.status,Status::Unique);
        assert_eq!(r.witnesses[0],digits(concat!("534678912","672195348","198342567",
            "859761423","426853791","713924856","961537284","287419635","345286179")));
        assert!(verify(3,&c,&r.witnesses[0]));
        assert_eq!(r,solve(3,&c,100_000).unwrap());
    }
    #[test]
    fn distinct_outcomes_and_input_errors() {
        let c = vec![0;16];
        let r = solve(2,&c,100_000).unwrap();
        assert_eq!(r.status,Status::Multiple);
        assert_ne!(r.witnesses[0],r.witnesses[1]);
        assert!(r.witnesses.iter().all(|b| verify(2,&c,b)));
        assert_eq!(solve(2,&c,0).unwrap().status,Status::BudgetExhausted);
        let mut bad = c.clone(); bad[0]=1; bad[1]=1;
        assert_eq!(solve(2,&bad,100).unwrap().status,Status::Unsatisfiable);
        assert_eq!(solve(0,&[],1),Err(InputError::UnsupportedOrder));
        assert_eq!(solve(2,&[],1),Err(InputError::WrongLength));
        bad[0]=5;
        assert_eq!(solve(2,&bad,1),Err(InputError::InvalidDigit));
    }
    // Independent brute-force cell-order receiver, not the exact-cover solver.
    fn enumerate4(board: &mut [usize;16], p: usize, out: &mut Vec<[usize;16]>) {
        if p==16 { out.push(*board); return; }
        let (r,c)=(p/4,p%4);
        for d in 1..=4 {
            if (0..p).any(|i| board[i]==d &&
                (i/4==r || i%4==c || (i/8==r/2 && (i%4)/2==c/2))) { continue; }
            board[p]=d;
            enumerate4(board,p+1,out);
            board[p]=0;
        }
    }
    #[test]
    fn independent_4x4_oracle() {
        let mut all=vec![];
        enumerate4(&mut [0;16],0,&mut all);
        assert_eq!(all.len(),288);
        for seed in 0..256usize {
            let mut clues=all[seed%all.len()];
            for (i,d) in clues.iter_mut().enumerate() {
                if (seed.rotate_left((i%8) as u32) ^ (i*13)) & 3 != 0 { *d=0; }
            }
            if seed%5==0 { clues[seed%16]=seed%4+1; }
            let expected=all.iter().filter(|b| clues.iter().zip(b.iter())
                .all(|(&c,&d)| c==0 || c==d)).count();
            let r=solve(2,&clues,100_000).unwrap();
            assert_eq!(r.status,match expected {0=>Status::Unsatisfiable,1=>Status::Unique,_=>Status::Multiple});
            assert_eq!(r.witnesses.len(),expected.min(2));
            assert!(r.witnesses.iter().all(|b| verify(2,&clues,b)));
        }
    }
    #[test]
    fn sixteen_and_one() {
        let n=16;
        let board:Vec<usize>=(0..n*n).map(|i| ((i/n)*4+(i/n)/4+i%n)%n+1).collect();
        let mut c=board.clone(); c[0]=0;
        let r=solve(4,&c,100).unwrap();
        assert_eq!(r.status,Status::Unique);
        assert_eq!(r.witnesses,vec![board]);
        assert_eq!(solve(1,&[0],10).unwrap().status,Status::Unique);
    }
}
