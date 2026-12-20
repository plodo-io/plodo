//! End to end against plodo-mock on 127.0.0.1 (port 0): the scripted run of `common`, plus two cases of the stub.

mod common;

use std::time::{Duration, Instant};

use common::{Audience, EMOJI, Host, scripted_run};
use plodo_api::config::Endpoints;
use plodo_mock::{Config, MockHandle, start};

const STEP: Duration = Duration::from_secs(3);

fn endpoints(m: &MockHandle) -> Endpoints {
    Endpoints {
        api: m.api_url(),
        stream: m.stream_url(),
    }
}

#[tokio::test]
async fn scripted_run_create_join_ten_votes_end() {
    let t0 = Instant::now();
    let m = start(Config::default()).await.unwrap();
    let r = scripted_run(&endpoints(&m), STEP).await;
    m.shutdown().await;
    r.unwrap();
    assert!(
        t0.elapsed() < Duration::from_secs(5),
        "took {:?}",
        t0.elapsed()
    );
}

#[tokio::test]
async fn a_second_audience_member_is_counted_too() {
    let m = start(Config::default()).await.unwrap();
    let ep = endpoints(&m);
    let host = Host::start(&ep, STEP).unwrap();
    let run = async {
        let id = host.create_and_connect().await?;
        let a = Audience::join(&ep, &id).await?;
        let b = Audience::join(&ep, &id).await?;
        for _ in 0..3 {
            a.vote(EMOJI[0]).await?;
        }
        for _ in 0..2 {
            b.vote(EMOJI[1]).await?;
        }
        b.vote(EMOJI[2]).await?;
        host.wait_counts(&[3, 2, 1]).await?;
        host.end().await
    }
    .await;
    host.shutdown().await;
    m.shutdown().await;
    run.unwrap();
}

#[tokio::test]
async fn b20_a_vote_for_an_emoji_that_is_not_an_option_is_not_counted() {
    let m = start(Config::default()).await.unwrap();
    let ep = endpoints(&m);
    let host = Host::start(&ep, STEP).unwrap();
    let run = async {
        let id = host.create_and_connect().await?;
        let a = Audience::join(&ep, &id).await?;
        a.vote(EMOJI[0]).await?;
        // The contract lets this through (it is only checked to be non-ASCII); the stub broadcasts it.
        a.vote("\u{1F984}").await?;
        a.vote(EMOJI[1]).await?;
        // The events arrive in order: once the later valid vote is counted, the stray one has been seen.
        host.wait_counts(&[1, 1, 0]).await?;
        assert_eq!(host.counts().iter().sum::<u64>(), 2);
        host.end().await
    }
    .await;
    host.shutdown().await;
    m.shutdown().await;
    run.unwrap();
}
