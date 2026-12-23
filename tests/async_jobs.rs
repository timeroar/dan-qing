use shadewisp::{
    provider::{Job, Kind, generate},
    storage::{Status, Store, Workspace},
};
use std::{io::Read, net::TcpListener, sync::mpsc, thread, time::Duration};

#[test]
fn abort_in_flight_http_then_ignore_its_join_error() {
    let sandbox = tempfile::tempdir().unwrap();
    let store = Store::at(sandbox.path().join("data"), sandbox.path().join("config"));
    let mut work = Workspace::default();
    work.current_mut().draft.prompt = "one photo".into();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut provider = Kind::Compatible.preset();
    provider.base_url = format!("http://{}", server.local_addr().unwrap());
    provider.model = "fixture".into();
    provider.api_key = "placeholder".into();
    let job = Job {
        provider,
        draft: work.chat_draft(),
        sources: vec![],
        strokes: vec![],
    };
    let ticket = work.start_chat().unwrap();
    let (ready, receive) = mpsc::channel();
    let worker = thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut buf = [0; 512];
        assert!(stream.read(&mut buf).unwrap() > 0);
        ready.send(()).unwrap();
        // No response is sent. Completion must be driven by cancellation.
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => continue,
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => break,
                Err(_) => panic!("request socket survived cancellation"),
            }
        }
    });
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let handle = runtime.spawn(generate(job));
    receive.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(work.cancel(ticket));
    handle.abort();
    let join = runtime.block_on(handle).err().unwrap();
    assert!(join.is_cancelled());
    assert!(
        !store
            .finish(&mut work, ticket, Err(join.into()), 0)
            .unwrap()
    );
    worker.join().unwrap();
    assert_eq!(work.current().history[0].status, Status::Cancelled);
    assert!(work.assets.is_empty());
}
