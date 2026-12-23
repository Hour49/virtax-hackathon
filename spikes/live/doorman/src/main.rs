//! Throwaway stand-in for the doorman: a virtax host service that asks its
//! worker which machine calls, and passes the request on to a program on the
//! server with that machine's ID. It takes the caller's address from the
//! connection, asks again for every request, and drops what a caller claims
//! to be.

use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use http_body_util::{Either, Full};
use hyper::body::{Bytes, Incoming};
use hyper::header::{HeaderName, HeaderValue};
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::{TcpListener, TcpStream, UnixStream};
use tonic::transport::{Channel, Endpoint, Uri};
use virtax_cluster_proto::WhoIsRequest;
use virtax_cluster_proto::hosted_client::HostedClient;

const LIMIT: Duration = Duration::from_secs(5);
type Failure = Box<dyn std::error::Error + Send + Sync>;
type Answer = Response<Either<Incoming, Full<Bytes>>>;

fn argument(name: &str) -> Result<String, Failure> {
    std::env::args()
        .find_map(|argument| argument.strip_prefix(name).map(str::to_owned))
        .ok_or_else(|| format!("{name} is missing").into())
}

fn refused(status: StatusCode, why: &str) -> Answer {
    eprintln!("refused: {why}");
    let mut answer = Response::new(Either::Right(Full::from("refused\n")));
    *answer.status_mut() = status;
    answer
}

async fn pass_on(
    mut request: Request<Incoming>,
    caller: IpAddr,
    mut worker: HostedClient<Channel>,
    control: &str,
) -> Result<Answer, Failure> {
    let asked = worker
        .who_is(WhoIsRequest {
            address: caller.to_string(),
        })
        .await;
    let machine = match asked {
        Ok(placed) => placed.into_inner().id,
        Err(status) => return Ok(refused(StatusCode::FORBIDDEN, status.message())),
    };
    let headers = request.headers_mut();
    let claimed: Vec<HeaderName> = headers
        .keys()
        .filter(|name| name.as_str().starts_with("x-") || name.as_str() == "forwarded")
        .cloned()
        .collect();
    for name in claimed {
        headers.remove(name);
    }
    headers.insert("x-vm-id", HeaderValue::from_str(&machine)?);
    headers.insert("x-vm-address", HeaderValue::from_str(&caller.to_string())?);

    let stream = TcpStream::connect(control).await?;
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(connection);
    Ok(sender.send_request(request).await?.map(Either::Left))
}

async fn serve(
    stream: TcpStream,
    caller: SocketAddr,
    worker: HostedClient<Channel>,
    control: String,
) {
    let service = hyper::service::service_fn(move |request| {
        let (worker, control) = (worker.clone(), control.clone());
        async move {
            let caller = caller.ip().to_canonical();
            let answer =
                tokio::time::timeout(LIMIT, pass_on(request, caller, worker, &control)).await;
            Ok::<_, Infallible>(match answer {
                Ok(Ok(answer)) => answer,
                Ok(Err(error)) => refused(StatusCode::BAD_GATEWAY, &error.to_string()),
                Err(_) => refused(StatusCode::GATEWAY_TIMEOUT, "too slow"),
            })
        }
    });
    if let Err(error) = hyper::server::conn::http1::Builder::new()
        .keep_alive(false)
        .serve_connection(TokioIo::new(stream), service)
        .await
    {
        eprintln!("a connection from {caller} ended: {error}");
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Failure> {
    let listen: IpAddr = argument("--listen=")?.parse()?;
    let control = argument("--control=")?;
    let socket = argument("--worker=")?;
    let channel = Endpoint::from_static("http://worker").connect_with_connector_lazy(
        tower::service_fn(move |_: Uri| {
            let socket = socket.clone();
            async move { UnixStream::connect(socket).await.map(TokioIo::new) }
        }),
    );
    let worker = HostedClient::new(channel);
    let listener = TcpListener::bind((listen, 80)).await?;
    println!("listening on {listen}:80, passing on to {control}");
    loop {
        match listener.accept().await {
            Ok((stream, caller)) => {
                tokio::spawn(serve(stream, caller, worker.clone(), control.clone()));
            }
            Err(error) => eprintln!("accept: {error}"),
        }
    }
}
