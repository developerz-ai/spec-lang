//! JSON-RPC 2.0 for a process that serves another one over its standard input and output. What frames a message, and
//! what the methods are, is for the protocol on top.

use crate::{Json, Object};
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// Why a request has no result.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub code: i64,
    pub message: String,
    pub data: Option<Json>,
}

impl Fault {
    pub const PARSE: i64 = -32700;
    pub const REQUEST: i64 = -32600;
    pub const METHOD: i64 = -32601;
    pub const PARAMS: i64 = -32602;

    pub fn new(code: i64, message: impl Into<String>) -> Fault {
        Fault { code, message: message.into(), data: None }
    }

    /// The method is not one of the server's.
    pub fn no_method(method: &str) -> Fault {
        Fault::new(Fault::METHOD, format!("no method `{method}`"))
    }
}

/// One message as it was received. A client's response is none: a server that asks nothing gets none.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Request { id: Json, method: String, params: Object },
    Notification { method: String, params: Object },
}

/// What answers the messages, one after the other.
pub trait Service {
    /// The method and the parameter of the notification that takes a request back.
    const CANCEL: (&'static str, &'static str);
    /// What a request that was taken back gets; `None` for no answer.
    fn cancelled() -> Option<Fault>;

    /// What a request gets whose answer would be old before it is read, by a message that waits behind it. Everything is
    /// answered where nobody says otherwise.
    fn outdated(_method: &str, _params: &Object, _later: &Message) -> Option<Fault> {
        None
    }

    fn request(&mut self, method: &str, params: &Object) -> Result<Json, Fault>;

    /// Messages to send, made with [`notification`].
    fn notified(&mut self, method: &str, params: &Object) -> Vec<Json>;

    /// A piece of what is left to do while no message waits, and what to say of it; `None` when nothing is.
    fn work(&mut self) -> Option<Vec<Json>> {
        None
    }

    /// Nothing more is to be answered.
    fn is_over(&self) -> bool {
        false
    }
}

pub fn notification(method: &str, params: Object) -> Json {
    Object::new().set("jsonrpc", "2.0").set("method", method).set("params", params).into()
}

fn response(id: Option<Json>, answer: Result<Json, Fault>) -> Json {
    let head = Object::new().set("jsonrpc", "2.0").set_opt("id", id);
    let whole = match answer {
        Ok(result) => head.set("result", result),
        Err(Fault { code, message, data }) => {
            head.set("error", Object::new().set("code", code).set("message", message).set_opt("data", data))
        }
    };
    whole.into()
}

/// A message, nothing for a response, or the answer to what is neither.
pub fn read(text: &str) -> Result<Option<Message>, Json> {
    let json = Json::parse(text).map_err(|e| response(None, Err(Fault::new(Fault::PARSE, e.to_string()))))?;
    let wrong = |id: Option<Json>, why: &str| Err(response(id, Err(Fault::new(Fault::REQUEST, why))));
    let Some(members) = json.as_obj() else { return wrong(None, "a message is one object") };
    let id = members.get("id").filter(|id| id.as_str().is_some() || id.as_int().is_some()).cloned();
    let Some(method) = members.get("method") else {
        let answers = members.get("result").or(members.get("error")).is_some();
        return if answers { Ok(None) } else { wrong(id, "a request has a `method`") };
    };
    let Some(method) = method.as_str().map(str::to_string) else { return wrong(id, "`method` is a text") };
    let params = match members.get("params") {
        None | Some(Json::Null) => Object::new(),
        Some(params) => match params.as_obj() {
            Some(params) => params.clone(),
            None => return wrong(id, "`params` is an object"),
        },
    };
    Ok(Some(match (id, members.get("id")) {
        (Some(id), _) => Message::Request { id, method, params },
        (None, None) => Message::Notification { method, params },
        (None, Some(_)) => return wrong(None, "an `id` is a text or a whole number"),
    }))
}

/// Messages that were read and not answered yet.
#[derive(Default)]
struct Waiting {
    messages: VecDeque<Result<Message, Json>>,
    /// The request that is being answered.
    current: Option<Json>,
    /// Those of them that were taken back.
    taken_back: Vec<Json>,
    ended: bool,
}

#[derive(Default)]
struct Queue {
    waiting: Mutex<Waiting>,
    more: Condvar,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        // A list of messages is whole whatever a thread that held it did.
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read<S: Service>(&self, incoming: impl Iterator<Item = String>) {
        for text in incoming {
            let message = match read(&text) {
                Ok(None) => continue,
                Ok(Some(message)) => Ok(message),
                Err(answer) => Err(answer),
            };
            let mut waiting = self.lock();
            match message {
                Ok(Message::Notification { method, params }) if method == S::CANCEL.0 => {
                    if let Some(id) = params.get(S::CANCEL.1).filter(|id| waiting.has(id)) {
                        waiting.taken_back.push(id.clone());
                    }
                }
                message => waiting.messages.push_back(message),
            }
            self.more.notify_one();
        }
        self.lock().ended = true;
        self.more.notify_one();
    }

    /// The next message; `Err(true)` when none waits yet, `Err(false)` when there will be none.
    fn next(&self) -> Result<Result<Message, Json>, bool> {
        let mut waiting = self.lock();
        let next = waiting.messages.pop_front().ok_or(!waiting.ended)?;
        if let Ok(Message::Request { id, .. }) = &next {
            waiting.current = Some(id.clone());
        }
        Ok(next)
    }

    fn wait(&self) {
        let waiting = self.lock();
        let none = |w: &mut Waiting| w.messages.is_empty() && !w.ended;
        drop(self.more.wait_while(waiting, none).unwrap_or_else(PoisonError::into_inner));
    }

    fn is_taken_back(&self, id: &Json) -> bool {
        self.lock().taken_back.contains(id)
    }

    fn outdated<S: Service>(&self, method: &str, params: &Object) -> Option<Fault> {
        let waiting = self.lock();
        waiting.messages.iter().flatten().find_map(|later| S::outdated(method, params, later))
    }

    fn answered(&self, id: &Json) {
        let mut waiting = self.lock();
        waiting.current = None;
        waiting.taken_back.retain(|other| other != id);
    }
}

impl Waiting {
    /// Whether a request is not answered yet.
    fn has(&self, id: &Json) -> bool {
        let is_it = |m: &Result<Message, Json>| matches!(m, Ok(Message::Request { id: other, .. }) if other == id);
        self.current.as_ref() == Some(id) || self.messages.iter().any(is_it)
    }
}

/// Answer the messages of `incoming` in their order until there are no more, and `send` what is said. One request is
/// worked on at a time, while the messages behind it are read, so that one can take it back. The error is `send`'s:
/// nobody listens any more.
pub fn serve<S: Service, E>(
    service: &mut S,
    incoming: impl Iterator<Item = String> + Send + 'static,
    mut send: impl FnMut(&Json) -> Result<(), E>,
) -> Result<(), E> {
    let queue = std::sync::Arc::new(Queue::default());
    let reader = std::sync::Arc::clone(&queue);
    // It may wait for a message that never comes, so nobody waits for it.
    std::thread::spawn(move || reader.read::<S>(incoming));
    while !service.is_over() {
        let said = match queue.next() {
            Err(false) => break,
            Err(true) => service.work().unwrap_or_else(|| {
                queue.wait();
                Vec::new()
            }),
            Ok(Err(answer)) => vec![answer],
            Ok(Ok(Message::Notification { method, params })) => service.notified(&method, &params),
            Ok(Ok(Message::Request { id, method, params })) => {
                let answer = match queue.outdated::<S>(&method, &params) {
                    _ if queue.is_taken_back(&id) => None,
                    Some(fault) => Some(Err(fault)),
                    None => Some(service.request(&method, &params)),
                };
                // Taken back while it was worked on, it has no answer either.
                let answer = answer.filter(|_| !queue.is_taken_back(&id)).or_else(|| S::cancelled().map(Err));
                queue.answered(&id);
                answer.map(|answer| response(Some(id), answer)).into_iter().collect()
            }
        };
        said.iter().try_for_each(&mut send)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};

    /// Answers with the method, once it is let to. A `stop` behind an `ask` makes its answer an old one.
    struct Slow {
        begun: Sender<()>,
        go: Receiver<()>,
    }

    impl Service for Slow {
        const CANCEL: (&'static str, &'static str) = ("cancel", "id");

        fn cancelled() -> Option<Fault> {
            Some(Fault::new(-1, "taken back"))
        }

        fn outdated(method: &str, _: &Object, later: &Message) -> Option<Fault> {
            let stops = matches!(later, Message::Notification { method, .. } if method == "stop");
            (method == "ask" && stops).then(|| Fault::new(-2, "old"))
        }

        fn request(&mut self, method: &str, _: &Object) -> Result<Json, Fault> {
            // Nobody listens after the first.
            let _ = self.begun.send(());
            self.go.recv().unwrap();
            Ok(method.into())
        }

        fn notified(&mut self, method: &str, params: &Object) -> Vec<Json> {
            vec![notification(method, params.clone())]
        }
    }

    /// The first request is worked on when it and the second are taken back; the third is not touched.
    #[test]
    fn a_request_can_be_taken_back_while_another_is_worked_on() {
        let ((begun, has_begun), (let_go, go)) = (channel(), channel());
        let request = |id: u32| format!(r#"{{"id":{id},"method":"m{id}"}}"#);
        let cancel = |id: u32| format!(r#"{{"method":"cancel","params":{{"id":{id}}}}}"#);
        let note = r#"{"method":"note","params":{}}"#.to_string();
        let lines = [request(1), request(2), request(3), cancel(1), cancel(2), cancel(9), note];
        let mut lines = lines.into_iter().enumerate();
        let incoming = std::iter::from_fn(move || match lines.next() {
            Some((i, line)) => {
                if i == 1 {
                    has_begun.recv().unwrap();
                }
                Some(line)
            }
            None => {
                // Every line before is read. The first and the third are answered.
                let_go.send(()).unwrap();
                let_go.send(()).unwrap();
                None
            }
        });
        let mut said = Vec::new();
        let sent = serve(&mut Slow { begun, go }, incoming, |m| {
            said.push(m.clone());
            Ok::<(), ()>(())
        });
        assert_eq!(sent, Ok(()));
        let back = |id: u32| response(Some(id.into()), Err(Fault::new(-1, "taken back")));
        let third = response(Some(3.into()), Ok("m3".into()));
        assert_eq!(said, [back(1), back(2), third, notification("note", Object::new())]);
    }

    /// While the first is worked on, the two behind it and what makes one of them old are read.
    #[test]
    fn a_request_whose_answer_would_be_old_is_not_worked_on() {
        let ((begun, has_begun), (let_go, go)) = (channel(), channel());
        let request = |id: u32, method: &str| format!(r#"{{"id":{id},"method":"{method}"}}"#);
        let stop = r#"{"method":"stop","params":{}}"#.to_string();
        let mut lines = [request(1, "first"), request(2, "ask"), request(3, "other"), stop].into_iter().enumerate();
        let incoming = std::iter::from_fn(move || match lines.next() {
            Some((i, line)) => {
                if i == 1 {
                    has_begun.recv().unwrap();
                }
                Some(line)
            }
            None => {
                let_go.send(()).unwrap();
                let_go.send(()).unwrap();
                None
            }
        });
        let mut said = Vec::new();
        let sent = serve(&mut Slow { begun, go }, incoming, |m| {
            said.push(m.clone());
            Ok::<(), ()>(())
        });
        assert_eq!(sent, Ok(()));
        let old = response(Some(2.into()), Err(Fault::new(-2, "old")));
        let answer = |id: u32, method: &str| response(Some(id.into()), Ok(method.into()));
        assert_eq!(said, [answer(1, "first"), old, answer(3, "other"), notification("stop", Object::new())]);
    }
}
