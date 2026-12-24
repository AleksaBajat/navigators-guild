fn main() {
    let port = std::env::args().nth(1).unwrap_or("7777".into());
    let listener = std::net::TcpListener::bind(format!("0.0.0.0:{port}")).unwrap_or_else(|e| { eprintln!("Cannot use port {port}: {e}"); std::process::exit(1) });
    println!("Waiting for players on port {port}");
    server::serve(listener, None);
}
