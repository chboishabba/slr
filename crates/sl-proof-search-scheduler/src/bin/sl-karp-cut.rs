//! Bounded text transport for the native candidate-only Karp kernel.
//! No external dependencies, network, storage or worker admission.
use sensiblaw_proof_search_scheduler::karp_cut::{Graph, SourceEdge, MAX_VERTICES, MAX_EDGES};
use std::io::{self, Read};
const MAX_BYTES: u64 = 1_048_576;

fn token(s: &str) -> bool {
    !s.is_empty() && s.len() <= 256 && s.bytes().all(|b| b.is_ascii_graphic())
}
fn run(input: &str) -> Result<String, String> {
    let mut lines = input.lines();
    let header: Vec<_> = lines.next().ok_or("missing header")?.split('\t').collect();
    if header.len() != 3 || header[0] != "KARP1" || !token(header[1]) {
        return Err("invalid header".into());
    }
    let budget = header[2].parse::<u64>().map_err(|_| "invalid budget")?;
    let mut vertices = Vec::new();
    let mut edges = Vec::new();
    let mut ended = false;
    for line in lines {
        if ended { return Err("trailing data".into()); }
        let fields: Vec<_> = line.split('\t').collect();
        match fields.as_slice() {
            ["V", id] if edges.is_empty() && vertices.len() < MAX_VERTICES && token(id) => {
                vertices.push((*id).to_owned());
            }
            ["E", id, from, to, weight] if edges.len() < MAX_EDGES && token(id) => {
                edges.push(SourceEdge {
                    source_ref: (*id).to_owned(),
                    from: from.parse().map_err(|_| "invalid source endpoint")?,
                    to: to.parse().map_err(|_| "invalid target endpoint")?,
                    weight: weight.parse().map_err(|_| "invalid signed weight")?,
                });
            }
            ["END"] => ended = true,
            _ => return Err("invalid row or capacity exceeded".into()),
        }
    }
    if !ended { return Err("missing terminator".into()); }
    let graph = Graph::new(header[1].to_owned(), vertices, edges)?;
    let receipt = graph.solve(budget)?;
    // Replay the selected binary witness, independently of the search ledger.
    if graph.score(&receipt.labels)? != receipt.score {
        return Err("selected score replay mismatch".into());
    }
    let labels: String = receipt.labels.iter().map(|&b| if b {'1'} else {'0'}).collect();
    Ok(format!("KARP1\t{}\t{}\t{}\t{}\t{}\t{}\n",
        receipt.revision, labels, receipt.score, receipt.upper_bound,
        receipt.visited_nodes, if receipt.optimal {1} else {0}))
}
fn main() {
    let mut input = String::new();
    let result = io::stdin().lock().take(MAX_BYTES + 1).read_to_string(&mut input)
        .map_err(|e| e.to_string()).and_then(|_| {
            if input.len() as u64 > MAX_BYTES { return Err("request too large".into()); }
            run(&input)
        });
    match result {
        Ok(output) => print!("{output}"),
        Err(error) => { eprintln!("karp-cut: {error}"); std::process::exit(2); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_triangle_wire() {
        let r = run("KARP1\trev\t64\nV\ta\nV\tb\nV\tc\nE\tp\t0\t1\t1\nE\tm\t1\t2\t3\nE\tc\t2\t0\t-9\nEND\n").unwrap();
        assert!(r.starts_with("KARP1\trev\t010\t4\t4\t"));
        assert!(r.ends_with("\t1\n"));
    }
    #[test]
    fn malformed_rejected() {
        assert!(run("KARP1\trev\t1\nV\ta\nE\te\t0\t0\t1\nEND\n").is_err());
        assert!(run("KARP1\trev\t1\nEND\nextra\n").is_err());
        assert!(run("KARP1\trev\t1\nV\ta\n").is_err());
    }
}
