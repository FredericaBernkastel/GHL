//! GHL's adder trees of the Life-like rules, as netlist files.
fn main() {
  let dir = std::env::args().nth(1).expect("usage: adder-dump OUT_DIR RULE..");
  for rule in std::env::args().skip(2) {
    let (b, s) = rule.trim_start_matches('B').split_once("/S").expect("B../S..");
    let mask = |t: &str| t.bytes().fold(0u16, |m, c| m | 1 << (c - b'0'));
    let net = ghl::Network::life_like(mask(b), mask(s), ghl::Neighbourhood::Moore);
    let (n, a, o, x) = net.counts();
    println!("{rule}\t{} gates (NOT {n}, AND {a}, OR {o}, XOR {x})\tdepth {}", net.gates().len(), net.depth());
    std::fs::write(format!("{dir}/{}.netlist", rule.replace('/', "_")), net.to_netlist()).unwrap();
  }
}
