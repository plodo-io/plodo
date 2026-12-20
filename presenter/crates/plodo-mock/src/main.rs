use plodo_mock::{Config, StreamAuth, start};

fn usage() -> ! {
    eprintln!(
        "usage: plodo-mock [--port N] [--stream-port N] [--stream-auth both|header-only]\n\
         \x20                 [--token-lifetime-secs N] [--demo-votes RATE] [--keepalive-ms N]"
    );
    std::process::exit(2)
}

#[tokio::main]
async fn main() {
    let mut config = Config::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage());
        match a.as_str() {
            "--port" => config.port = Some(value().parse().unwrap_or_else(|_| usage())),
            "--stream-port" => {
                config.stream_port = Some(value().parse().unwrap_or_else(|_| usage()))
            }
            "--demo-votes" => config.demo_votes = Some(value().parse().unwrap_or_else(|_| usage())),
            "--keepalive-ms" => {
                config.keepalive = Some(std::time::Duration::from_millis(
                    value().parse().unwrap_or_else(|_| usage()),
                ))
            }
            "--stream-auth" => {
                config.stream_auth = value().parse::<StreamAuth>().unwrap_or_else(|e| {
                    eprintln!("{e}");
                    usage()
                })
            }
            "--token-lifetime-secs" => {
                config.token_lifetime_secs = value().parse().unwrap_or_else(|_| usage())
            }
            _ => usage(),
        }
    }
    let handle = match start(config).await {
        Ok(h) => h,
        Err(e) => {
            eprintln!("plodo-mock: cannot start: {e}");
            std::process::exit(1);
        }
    };
    println!("REST   {}", handle.rest_base());
    println!("stream {}", handle.stream_url());
    println!(
        "PLODO_API={} PLODO_STREAM={}",
        handle.api_url(),
        handle.stream_url()
    );
    let _ = tokio::signal::ctrl_c().await;
    handle.shutdown().await;
}
