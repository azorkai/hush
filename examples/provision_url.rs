//! Smoke test for the toolchain: asks the Signal provisioning service for one
//! linking URL, prints only its shape (never the key material), and exits
//! without completing a link.
use futures::{channel::oneshot, future};
use presage::libsignal_service::configuration::SignalServers;
use presage::model::identity::OnNewIdentity;
use presage::Manager;
use presage_store_sqlite::SqliteStore;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let store = SqliteStore::open("sqlite::memory:", OnNewIdentity::Trust).await?;
    let (tx, rx) = oneshot::channel();
    let link = Manager::link_secondary_device(store, SignalServers::Production, "hush-smoke".into(), tx);
    let show = async move {
        match rx.await {
            Ok(url) => {
                let q = url.query().unwrap_or("");
                println!(
                    "provisioning url ok: scheme={} host={} query_len={} has_uuid={} has_pub_key={}",
                    url.scheme(),
                    url.host_str().unwrap_or(""),
                    q.len(),
                    q.contains("uuid="),
                    q.contains("pub_key=")
                );
            }
            Err(e) => println!("provisioning failed: {e}"),
        }
    };
    // Stop as soon as the URL arrives: dropping the link future closes the socket.
    futures::pin_mut!(link);
    futures::pin_mut!(show);
    match future::select(link, show).await {
        future::Either::Left((res, _)) => println!("link finished early: {:?}", res.err().map(|e| e.to_string())),
        future::Either::Right(_) => {}
    }
    Ok(())
}
