//! Runs the packed plugin without Discord: every call it makes to Sunbird is answered here with
//! made-up data, and nothing leaves the computer.
//!
//! `cargo run -- <command-pack.wasm> [folder for the pictures it makes]`

use std::{collections::BTreeMap, path::PathBuf, time::{Duration, Instant}};

use serde_json::{Value as Json, json};
use wasmtime::{
    AsContextMut, Config, Engine, Result, Store, StoreContextMut, bail,
    component::{Component, Func, Instance, Linker, ResourceDynamic, ResourceType, Val, types::ComponentItem},
};

const CHANNEL: u64 = 555;
const GUILD: u64 = 777;
const ME: u64 = 1001;

/// What a handle the plugin holds stands for.
enum Object {
    Json(Json),
    /// An upload request's file names.
    Body(Vec<String>),
    Attachment { body: u32, at: usize },
    Payload(Json),
    Other,
}

#[derive(Default)]
struct Host {
    objects: Vec<Object>,
    commands: BTreeMap<String, u32>,
    /// Handles the plugin let go of.
    dropped: Vec<u32>,
    /// Names whose handle is `rep`.
    names: BTreeMap<u32, String>,
    storage: BTreeMap<String, String>,
    settings: BTreeMap<String, Val>,
    deferred: Vec<(u32, u64)>,
    shown: Vec<String>,
    writes: Vec<(String, String, String)>,
    puts: Vec<Vec<u8>>,
    fetched: Vec<String>,
    saved: Vec<(String, Vec<u8>)>,
    routes: Vec<(u32, String)>,
    logs: Vec<String>,
    clock: u64,
    /// Discord refuses everything while set.
    refusing: bool,
    picture: Vec<u8>,
}

fn text(value: impl Into<String>) -> Val {
    Val::String(value.into())
}

fn some(value: Option<Val>) -> Val {
    Val::Option(value.map(Box::new))
}

fn ok(value: Option<Val>) -> Val {
    Val::Result(Ok(value.map(Box::new)))
}

fn record(fields: Vec<(&str, Val)>) -> Val {
    Val::Record(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

fn string(value: &Val) -> String {
    match value {
        Val::String(text) | Val::Enum(text) => text.clone(),
        other => panic!("not text: {other:?}"),
    }
}

fn field<'a>(value: &'a Val, name: &str) -> &'a Val {
    let Val::Record(fields) = value else { panic!("not a record: {value:?}") };
    &fields.iter().find(|(key, _)| key == name).unwrap_or_else(|| panic!("no {name}")).1
}

fn bytes(value: &Val) -> Vec<u8> {
    let Val::List(items) = value else { panic!("not bytes") };
    items.iter().map(|item| if let Val::U8(byte) = item { *byte } else { panic!("not a byte") }).collect()
}

fn byte_list(bytes: &[u8]) -> Val {
    Val::List(bytes.iter().map(|byte| Val::U8(*byte)).collect())
}

/// Handles are told apart by the resource's name, which interfaces share when they share the type.
fn type_id(name: &str) -> u32 {
    name.bytes().fold(7, |hash: u32, byte| hash.wrapping_mul(31).wrapping_add(byte.into()))
}

type Cx<'a> = StoreContextMut<'a, Host>;

fn hand(cx: &mut Cx, name: &str, object: Object) -> Result<Val> {
    let rep = cx.data().objects.len() as u32;
    cx.data_mut().objects.push(object);
    Ok(Val::Resource(ResourceDynamic::new_own(rep, type_id(name)).try_into_resource_any(cx.as_context_mut())?))
}

fn rep(cx: &mut Cx, value: &Val) -> Result<u32> {
    let Val::Resource(handle) = value else { bail!("not a handle: {value:?}") };
    Ok(ResourceDynamic::try_from_resource_any(*handle, cx.as_context_mut())?.rep())
}

fn json_of(cx: &mut Cx, value: &Val) -> Result<Json> {
    let rep = rep(cx, value)?;
    match &cx.data().objects[rep as usize] {
        Object::Json(json) | Object::Payload(json) => Ok(json.clone()),
        _ => bail!("not json"),
    }
}

/// The value a settings field starts with.
fn default_of(kind: &Val) -> Val {
    let variant = |name: &str, value: Val| Val::Variant(name.to_owned(), Some(Box::new(value)));
    let Val::Variant(name, Some(inner)) = kind else { return Val::Variant("none".to_owned(), None) };
    match name.as_str() {
        "basic" => default_of(inner),
        "switch" => variant("switch", field(inner, "default").clone()),
        "select" => variant("text", field(inner, "default").clone()),
        "text" | "multiline" => variant("text", (**inner).clone()),
        "number" => variant("number", (**inner).clone()),
        other => panic!("unexpected setting kind {other}"),
    }
}

/// Discord's answers.
fn discord(path: &str) -> (u16, Json) {
    let path = path.split('?').next().unwrap_or_default();
    match path {
        "/users/@me/invites" => (200, json!([{"code": "abc", "uses": 1, "max_uses": 5, "expires_at": "2027-01-01T00:00:00+00:00"}])),
        "/users/@me/affinities/v2/users" => (200, json!({"user_affinities": (0..25).map(|at| json!({
            "other_user_id": (2000 + at).to_string(), "communication_probability": 1.0 - f64::from(at) / 30.0,
        })).collect::<Vec<_>>()})),
        _ if path.ends_with("/application-command-index") => (200, json!({"application_commands": [{}, {}]})),
        _ if path.starts_with("/users/") => (200, json!({"id": "1", "avatar": "hash"})),
        _ => (404, json!({})),
    }
}

/// Websites' answers.
fn site(host: &Host, url: &str) -> (u16, Vec<u8>) {
    let json = |value: Json| (200, value.to_string().into_bytes());
    match url {
        _ if url.contains("api.thecatapi.com") => json(json!([{"url": "https://cats.example/1.jpg"}])),
        _ if url.contains("dog.ceo") => json(json!({"message": "https://dogs.example/1.jpg"})),
        _ if url.contains("nekos.best/api/v2/neko") => json(json!({"results": [{"url": "https://nekos.example/1.png"}]})),
        _ if url.contains("nekos.best") => json(json!({"results": [{"url": "https://boys.example/1.png"}]})),
        "https://song.link/https://s.example/1?v=2&t=9" => (200, b"{\"entityUniqueId\":1}".to_vec()),
        _ if url.contains("song.link") => (200, b"Not Found".to_vec()),
        _ if url.contains("cdn.discordapp.com") || url.contains("pictures.example") => (200, host.picture.clone()),
        _ if url.contains("gone.example") => (404, vec![]),
        _ if url.contains("gifs.example") => (200, vec![]),
        _ => (500, vec![]),
    }
}

fn answer(cx: &mut Cx, interface: &str, func: &str, args: &[Val]) -> Result<Option<Val>> {
    let whole = |json: &Json| json.as_i64().or_else(|| json.as_str()?.parse().ok());
    Ok(Some(match (interface, func) {
        ("host", "running-on") => Val::Enum("windows".to_owned()),
        ("host", "sunbird-version") => text("test"),
        ("host", "current-user") => some(Some(Val::U64(ME))),
        ("host", "now") => {
            cx.data_mut().clock += 1;
            Val::U64(1_800_000_000_000 + cx.data().clock)
        }
        ("host", "local-offset") => some(Some(Val::S32(3600))),
        ("host", "sleep") => {
            if let Val::U32(ms) = args[0] {
                cx.data_mut().clock += u64::from(ms);
            }
            return Ok(None);
        }
        ("host", "defer") => {
            let (Val::U32(tag), Val::U64(id)) = (&args[0], &args[1]) else { bail!("defer") };
            cx.data_mut().deferred.push((*tag, *id));
            return Ok(None);
        }
        ("log", "write") => {
            cx.data_mut().logs.push(string(&args[1]));
            return Ok(None);
        }
        ("ui", "toast") => {
            cx.data_mut().shown.push(format!("toast {args:?}"));
            return Ok(None);
        }
        ("storage", "get") => some(cx.data().storage.get(&string(&args[0])).map(text)),
        ("storage", "set") => {
            let json = string(&args[1]);
            serde_json::from_str::<Json>(&json).map_err(|err| wasmtime::Error::msg(format!("stored bad JSON {json}: {err}")))?;
            cx.data_mut().storage.insert(string(&args[0]), json);
            ok(None)
        }
        ("settings", "define" | "define-page") => {
            let Val::List(fields) = &args[0] else { bail!("define") };
            for item in fields {
                cx.data_mut().settings.insert(string(field(item, "key")), default_of(field(item, "kind")));
            }
            return Ok(None);
        }
        ("settings", "get") => {
            let key = string(&args[0]);
            match cx.data().settings.get(&key) {
                Some(value) => value.clone(),
                None => bail!("setting {key} was never defined"),
            }
        }
        ("commands", "declare-command") => {
            let Val::U32(tag) = args[0] else { bail!("tag") };
            let name = string(&args[1]);
            if cx.data().commands.contains_key(&name) {
                return Ok(Some(Val::Result(Err(Some(Box::new(Val::Variant("taken".to_owned(), None)))))));
            }
            lint(&name, &string(&args[2]), &args[4])?;
            let handle = hand(cx, "command", Object::Other)?;
            let rep = cx.data().objects.len() as u32 - 1;
            cx.data_mut().names.insert(rep, name.clone());
            cx.data_mut().commands.insert(name, tag);
            ok(Some(handle))
        }
        ("json", "[static]value.parse") => match serde_json::from_str(&string(&args[0])) {
            Ok(json) => some(Some(hand(cx, "value", Object::Json(json))?)),
            Err(_) => some(None),
        },
        ("json", "[method]value.get") => {
            let found = json_of(cx, &args[0])?.get(string(&args[1])).cloned();
            some(found.map(|json| hand(cx, "value", Object::Json(json))).transpose()?)
        }
        ("json", "[method]value.items") => {
            let items = json_of(cx, &args[0])?.as_array().cloned().unwrap_or_default();
            Val::List(items.into_iter().map(|json| hand(cx, "value", Object::Json(json))).collect::<Result<_>>()?)
        }
        ("json", "[method]value.entries") => {
            let entries = json_of(cx, &args[0])?.as_object().cloned().unwrap_or_default();
            let pairs = entries.into_iter().map(|(key, json)| Ok(Val::Tuple(vec![text(key), hand(cx, "value", Object::Json(json))?])));
            Val::List(pairs.collect::<Result<_>>()?)
        }
        ("json", "[method]value.text") => some(json_of(cx, &args[0])?.as_str().map(text)),
        ("json", "[method]value.boolean") => some(json_of(cx, &args[0])?.as_bool().map(Val::Bool)),
        ("json", "[method]value.number") => some(json_of(cx, &args[0])?.as_f64().map(Val::Float64)),
        ("json", "[method]value.integer") => some(whole(&json_of(cx, &args[0])?).map(Val::S64)),
        ("json", "[method]value.unsigned") => some(whole(&json_of(cx, &args[0])?).map(|id| Val::U64(id as u64))),
        ("discord", "get") => {
            let path = string(&args[0]);
            let (status, body) = if cx.data().refusing { (403, json!({})) } else { discord(&path) };
            ok(Some(record(vec![("status", Val::U16(status)), ("body", text(body.to_string()))])))
        }
        ("discord", "favorite-gifs") => {
            let gif = |url: &str| record(vec![("url", text(url)), ("src", text(url)), ("width", Val::U32(1)), ("height", Val::U32(1))]);
            ok(Some(Val::List(vec![gif("https://gifs.example/a"), gif("https://gone.example/b"), gif("https://gifs.example/c")])))
        }
        ("discord-write", "send") => {
            let (method, path) = (string(field(&args[0], "method")), string(field(&args[0], "path")));
            let Val::Option(body) = field(&args[0], "body") else { bail!("body") };
            let body = body.as_deref().map(string).unwrap_or_default();
            if !body.is_empty() {
                serde_json::from_str::<Json>(&body).map_err(|err| wasmtime::Error::msg(format!("sent bad JSON {body}: {err}")))?;
            }
            let reply = if path.ends_with("/attachments") {
                json!({"attachments": [{"upload_url": "https://uploads.example/slot", "upload_filename": "up/loaded"}]})
            } else {
                json!({"code": "new", "uses": 0, "max_uses": 5, "expires_at": null})
            };
            cx.data_mut().writes.push((method, path, body));
            let status = if cx.data().refusing { 403 } else { 200 };
            ok(Some(record(vec![("status", Val::U16(status)), ("body", text(reply.to_string()))])))
        }
        ("discord-write", "intercept-requests") => {
            let Val::U32(tag) = args[0] else { bail!("tag") };
            cx.data_mut().routes.push((tag, format!("{:?}", args[1])));
            hand(cx, "interceptor", Object::Other)?
        }
        ("http", "require-grant") => return Ok(None),
        ("http", "fetch") => {
            let (method, url) = (string(field(&args[0], "method")), string(field(&args[0], "url")));
            let (status, body) = if method == "put" {
                let Val::Option(Some(body)) = field(&args[0], "body") else { bail!("empty upload") };
                let body = bytes(body);
                cx.data_mut().puts.push(body);
                (200, vec![])
            } else {
                site(cx.data(), &url)
            };
            cx.data_mut().fetched.push(format!("{method} {url}"));
            ok(Some(record(vec![("status", Val::U16(status)), ("headers", Val::List(vec![])), ("body", byte_list(&body))])))
        }
        ("files", "save-as") => {
            cx.data_mut().saved.push((string(&args[0]), vec![]));
            let handle = hand(cx, "file", Object::Other)?;
            ok(Some(some(Some(handle))))
        }
        ("files", "[method]file.name") => {
            rep(cx, &args[0])?;
            text(cx.data().saved.last().map(|file| file.0.clone()).unwrap_or_default())
        }
        ("files", "[method]file.write") => {
            rep(cx, &args[0])?;
            let chunk = bytes(&args[1]);
            cx.data_mut().saved.last_mut().unwrap().1.extend(chunk);
            ok(None)
        }
        ("messages", "show-local") => {
            let shown = string(&args[1]);
            cx.data_mut().shown.push(shown);
            some(Some(hand(cx, "local-message", Object::Other)?))
        }
        ("messages", "hook-send") => hand(cx, "send-hook", Object::Other)?,
        ("gateway-send", "intercept") => {
            let handle = hand(cx, "send-hook", Object::Other)?;
            ok(Some(handle))
        }
        ("gateway", "subscribe") | ("rewrite", "intercept") => {
            let handle = hand(cx, "subscription", Object::Other)?;
            ok(Some(handle))
        }
        ("gateway", "[method]payload.json") => {
            let json = json_of(cx, &args[0])?;
            hand(cx, "value", Object::Json(json))?
        }
        ("stores", "sql") => {
            let query = string(&args[0]);
            let cells = if query.contains("'$.roles'") {
                vec!["2001", "2002"]
            } else if query.contains("FROM channels") {
                vec!["555"]
            } else {
                vec![]
            };
            let rows = cells.into_iter().map(|cell| Val::List(vec![Val::Variant("text".to_owned(), Some(Box::new(text(cell))))]));
            ok(Some(record(vec![("columns", Val::List(vec![text("a")])), ("rows", Val::List(rows.collect()))])))
        }
        ("entities", "[method]body.uploads") => {
            let body = rep(cx, &args[0])?;
            let Object::Body(files) = &cx.data().objects[body as usize] else { bail!("not a body") };
            let count = files.len();
            Val::List((0..count).map(|at| hand(cx, "attachment", Object::Attachment { body, at })).collect::<Result<_>>()?)
        }
        ("entities", "[method]attachment.filename" | "[method]attachment.set-filename") => {
            let own = rep(cx, &args[0])?;
            let Object::Attachment { body, at } = cx.data().objects[own as usize] else { bail!("not a file") };
            let Object::Body(files) = &mut cx.data_mut().objects[body as usize] else { bail!("not a body") };
            if let Some(name) = args.get(1) {
                files[at] = string(name);
                ok(None)
            } else {
                some(Some(text(files[at].clone())))
            }
        }
        _ => bail!("the test host has no {interface}.{func}"),
    }))
}

/// Discord's own rules for a command.
fn lint(name: &str, about: &str, shape: &Val) -> Result<()> {
    let named = |name: &str| (1..=32).contains(&name.chars().count()) && !name.contains(' ') && name.to_lowercase() == name;
    let told = |about: &str| (1..=100).contains(&about.chars().count());
    if !named(name) || !told(about) {
        bail!("/{name} has a bad name or description");
    }
    let options = |list: &Val| -> Result<()> {
        let Val::List(items) = list else { bail!("options") };
        let mut optional = false;
        for item in items {
            let option = string(field(item, "name"));
            let required = matches!(field(item, "required"), Val::Bool(true));
            let Val::List(choices) = field(item, "choices") else { bail!("choices") };
            if !named(&option) || !told(&string(field(item, "description"))) || (required && optional) || choices.len() > 25 {
                bail!("/{name} {option} breaks Discord's rules");
            }
            optional |= !required;
        }
        if items.len() > 25 {
            bail!("/{name} has too many options");
        }
        Ok(())
    };
    let Val::Variant(kind, Some(inner)) = shape else { bail!("shape") };
    if kind == "options" {
        return options(inner);
    }
    let Val::List(branches) = &**inner else { bail!("branches") };
    for branch in branches {
        let Val::Variant(_, Some(branch)) = branch else { bail!("branch") };
        options(field(branch, "options"))?;
    }
    Ok(())
}

struct Run {
    store: Store<Host>,
    instance: Instance,
    failed: usize,
    passed: usize,
    slowest: (Duration, String),
}

impl Run {
    async fn new(engine: &Engine, component: &Component, host: Host) -> Result<Self> {
        let mut linker = Linker::<Host>::new(engine);
        for (name, item) in component.component_type().imports(engine) {
            let ComponentItem::ComponentInstance(types) = item.ty else { continue };
            let short = name.trim_start_matches("sunbird:plugin/").split('@').next().unwrap_or_default().to_owned();
            let mut into = linker.instance(name)?;
            for (func, item) in types.exports(engine) {
                match item.ty {
                    ComponentItem::Resource(_) => {
                        into.resource(func, ResourceType::host_dynamic(type_id(func)), |mut cx, rep| {
                            let host = cx.data_mut();
                            host.dropped.push(rep);
                            if let Some(name) = host.names.remove(&rep) {
                                host.commands.remove(&name);
                            }
                            Ok(())
                        })?;
                    }
                    ComponentItem::ComponentFunc(ty) => {
                        let (short, label) = (short.clone(), func.to_owned());
                        if ty.async_() {
                            into.func_new_concurrent(func, move |accessor, _, args, results| {
                                let (short, label) = (short.clone(), label.clone());
                                Box::pin(async move {
                                    tokio::task::yield_now().await;
                                    let value = accessor.with(|mut access| answer(&mut access.as_context_mut(), &short, &label, args))?;
                                    if let Some(value) = value {
                                        results[0] = value;
                                    }
                                    Ok(())
                                })
                            })?;
                        } else {
                            into.func_new(func, move |mut cx, _, args, results| {
                                if let Some(value) = answer(&mut cx, &short, &label, args)? {
                                    results[0] = value;
                                }
                                Ok(())
                            })?;
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut store = Store::new(engine, host);
        let instance = linker.instantiate_async(&mut store, component).await?;
        Ok(Self { store, instance, failed: 0, passed: 0, slowest: (Duration::ZERO, String::new()) })
    }

    fn func(&mut self, interface: &str, name: &str) -> Result<Func> {
        let path = format!("sunbird:plugin/{interface}@0.1.0");
        let Some(outer) = self.instance.get_export_index(&mut self.store, None, &path) else { bail!("no {path}") };
        let Some(inner) = self.instance.get_export_index(&mut self.store, Some(&outer), name) else { bail!("no {path} {name}") };
        self.instance.get_func(&mut self.store, inner).ok_or_else(|| wasmtime::Error::msg("not a function"))
    }

    async fn call(&mut self, interface: &str, name: &str, args: &[Val], returns: bool) -> Result<Val> {
        let func = self.func(interface, name)?;
        let mut results = vec![Val::Bool(false); usize::from(returns)];
        func.call_async(&mut self.store, args, &mut results).await?;
        Ok(results.pop().unwrap_or(Val::Bool(false)))
    }

    /// Runs a command to its end, and gives what it sent, if anything.
    async fn run(&mut self, name: &str, path: &[&str], args: &[(&str, Val)]) -> Result<Option<String>> {
        let Some(&tag) = self.store.data().commands.get(name) else { bail!("/{name} isn't declared") };
        let host = self.store.data_mut();
        (host.shown, host.writes, host.puts, host.saved, host.fetched) = Default::default();
        let started = Instant::now();
        let arguments = args.iter().map(|(name, value)| record(vec![("name", text(*name)), ("value", value.clone())])).collect();
        let invocation = record(vec![
            ("path", Val::List(path.iter().map(|part| text(*part)).collect())),
            ("arguments", Val::List(arguments)),
        ]);
        let outcome = self.call("invocations-handler", "run", &[Val::U32(tag), invocation, place()], true).await?;
        while let Some((tag, id)) = self.store.data_mut().deferred.pop() {
            self.call("lifecycle", "deferred", &[Val::U32(tag), Val::U64(id)], false).await?;
        }
        if started.elapsed() > self.slowest.0 {
            self.slowest = (started.elapsed(), name.to_owned());
        }
        Ok(match outcome {
            Val::Variant(kind, Some(value)) if kind == "send" => Some(string(&value)),
            _ => self.store.data().writes.iter().find(|write| write.1 == format!("/channels/{CHANNEL}/messages")).map(|write| {
                serde_json::from_str::<Json>(&write.2).unwrap()["content"].as_str().unwrap_or_default().to_owned()
            }),
        })
    }

    fn check(&mut self, what: &str, good: bool, detail: impl std::fmt::Debug) {
        if good {
            self.passed += 1;
        } else {
            self.failed += 1;
            println!("FAILED {what}: {detail:?}");
        }
    }

    /// Runs a command that should send a message `good` accepts.
    async fn sends(&mut self, name: &str, args: &[(&str, Val)], good: impl Fn(&str) -> bool) -> Result<()> {
        let sent = self.run(name, &[], args).await?;
        let shown = self.store.data().shown.clone();
        self.check(name, sent.as_deref().is_some_and(good), (&sent, shown));
        Ok(())
    }

    /// Runs a command that should send nothing and show the user something `good` accepts.
    async fn tells(&mut self, name: &str, path: &[&str], args: &[(&str, Val)], good: impl Fn(&str) -> bool) -> Result<()> {
        let sent = self.run(name, path, args).await?;
        let shown = self.store.data().shown.clone();
        self.check(name, sent.is_none() && shown.last().is_some_and(|text| good(text)), (sent, shown));
        Ok(())
    }

    /// Runs a command that should upload one file, and gives the file.
    async fn uploads(&mut self, name: &str, args: &[(&str, Val)], magic: &[u8]) -> Result<Vec<u8>> {
        self.run(name, &[], args).await?;
        let host = self.store.data();
        let file = host.puts.first().cloned().unwrap_or_default();
        let posted = host.writes.len() == 2 && host.writes[1].2.contains("\"uploaded_filename\":\"up/loaded\"");
        let detail = (file.len(), host.shown.clone(), host.writes.clone());
        self.check(name, posted && file.starts_with(magic), detail);
        Ok(file)
    }
}

fn place() -> Val {
    record(vec![("channel", some(Some(Val::U64(CHANNEL)))), ("guild", some(Some(Val::U64(GUILD))))])
}

fn typed(value: &str) -> Val {
    Val::Variant("text".to_owned(), Some(Box::new(text(value))))
}

fn number(value: i64) -> Val {
    Val::Variant("integer".to_owned(), Some(Box::new(Val::S64(value))))
}

fn flag(value: bool) -> Val {
    Val::Variant("boolean".to_owned(), Some(Box::new(Val::Bool(value))))
}

fn id(kind: &str, value: u64) -> Val {
    Val::Variant(kind.to_owned(), Some(Box::new(Val::U64(value))))
}

fn file(name: &str, content: &[u8]) -> Val {
    let file = record(vec![("filename", text(name)), ("content-type", text("image/png")), ("bytes", byte_list(content))]);
    Val::Variant("attachment".to_owned(), Some(Box::new(file)))
}

fn request(path: &str) -> Val {
    record(vec![
        ("method", Val::Enum("post".to_owned())),
        ("path", text(path)),
        ("endpoint", some(None)),
        ("channel", some(Some(Val::U64(CHANNEL)))),
        ("guild", some(None)),
        ("message", some(None)),
        ("user", some(None)),
        ("query", Val::List(vec![])),
    ])
}

async fn everything(engine: &Engine, component: &Component, picture: Vec<u8>, out: Option<PathBuf>) -> Result<bool> {
    let host = Host { picture: picture.clone(), ..Host::default() };
    let mut run = Run::new(engine, component, host).await?;
    let started = Instant::now();
    let init = run.call("lifecycle", "init", &[], true).await?;
    println!("init took {:?}", started.elapsed());
    run.check("init", matches!(init, Val::Result(Ok(_))), &init);
    let (count, logs) = (run.store.data().commands.len(), run.store.data().logs.clone());
    run.check("all commands declared, no warnings", count == 68 && logs.is_empty(), (count, logs));

    let faces: Vec<String> = {
        let host = run.store.data();
        host.commands.iter().filter(|(_, tag)| **tag >= 500).map(|(name, _)| name.clone()).collect()
    };
    run.check("24 faces", faces.len() == 24, faces.len());
    for face in &faces {
        run.sends(face, &[("message", typed("hey"))], |text| text.starts_with("hey ") && text.len() > 5).await?;
        run.sends(face, &[], |text| !text.is_empty() && !text.contains("hey")).await?;
    }

    let hello = [("message", typed("Hello there"))];
    run.sends("choose", &[("choices", typed("a, b"))], |text| ["I pick **a**", "I pick **b**"].contains(&text)).await?;
    run.sends("rolldice", &[], |text| text.contains("out of 6")).await?;
    run.sends("rolldice", &[("sides", number(20))], |text| text.contains("out of 20")).await?;
    run.sends("flipcoin", &[], |text| text.contains("Heads") || text.contains("Tails")).await?;
    run.sends("ask", &hello, |text| text.starts_with("> Hello there\n🔮 ")).await?;
    run.sends("randomnumber", &[("min", number(4)), ("max", number(4))], |text| text.starts_with("4 (")).await?;
    run.sends("mock", &hello, |text| text != "Hello there" && text.eq_ignore_ascii_case("hello there")).await?;
    run.sends("freaky", &hello, |text| !text.contains('H')).await?;
    run.sends("uwuify", &hello, |text| text.contains('w')).await?;
    run.sends("morse", &[("message", typed("SOS"))], |text| text.contains("... --- ...")).await?;
    run.sends("slap", &[("victim", typed("Bob"))], |text| text.contains("<@1001> slaps Bob")).await?;
    let upper = [("text", typed("abc")), ("case", typed("upper")), ("repeat", number(2)), ("reverse", flag(true))];
    run.sends("transform", &upper, |text| text == "CBACBA").await?;
    let long = [("text", typed("abc")), ("case", typed("same")), ("repeat", number(2000))];
    run.tells("transform", &[], &long, |_| true).await?;
    run.sends("googlethat", &[("input", typed("a b&c"))], |text| text == "https://www.google.com/search?q=a%20b%26c").await?;
    run.tells("wordcount", &[], &hello, |text| text == "Words: 2. Characters: 11.").await?;
    run.tells("ping", &[], &[], |text| text.contains("Pong")).await?;
    run.tells("echo", &[], &hello, |text| text == "Hello there").await?;
    run.tells("countdown", &[], &[("number", number(3))], |text| text.contains("Go")).await?;
    let steps = run.store.data().shown.len();
    run.check("countdown shows each number", steps == 4, steps);
    run.sends("systeminfo", &[], |text| text.contains("Windows") && text.contains("UTC+01:00")).await?;
    run.sends("getuptime", &[], |text| text.contains("open for")).await?;
    run.sends("gettime", &[], |text| text.starts_with("<t:18") && text.ends_with(":F>")).await?;
    run.sends("pack-debug", &[], |text| text.contains("68 of 68 commands ready")).await?;
    run.tells("pack-commands", &[], &[], |text| text.matches("`/").count() == 68).await?;

    run.sends("randomanimal", &[("animal", typed("cat"))], |text| text == "https://cats.example/1.jpg").await?;
    run.sends("randomanimal", &[("animal", typed("dog"))], |text| text == "https://dogs.example/1.jpg").await?;
    run.sends("nekos", &[], |text| text == "https://nekos.example/1.png").await?;
    run.sends("anime-boys", &[], |text| text == "https://boys.example/1.png").await?;
    run.sends("anime-boys", &[("cat", flag(true))], |text| text == "https://boys.example/1.png").await?;
    run.sends("gifroulette", &[], |text| text.contains(".example/")).await?;

    let mut files = Vec::new();
    files.push(("petpet-file.gif", run.uploads("petpet", &[("image", file("a.png", &picture))], b"GIF8").await?));
    files.push(("petpet-link.gif", run.uploads("petpet", &[("url", typed("https://pictures.example/a"))], b"GIF8").await?));
    let person = [("user", id("user", 2001)), ("resolution", number(512)), ("delay", number(20))];
    files.push(("petpet-person.gif", run.uploads("petpet", &person, b"GIF8").await?));
    let small = [("image", file("cat.png", &picture)), ("width", number(64))];
    files.push(("imgtogif.gif", run.uploads("imgtogif", &small, b"GIF8").await?));
    let named = run.store.data().writes.last().is_some_and(|write| write.2.contains("\"cat.gif\""));
    run.check("imgtogif keeps the name", named, ());
    files.push(("friendcloud.png", run.uploads("friendcloud", &[("send", flag(true)), ("count", number(40))], b"\x89PNG").await?));
    run.tells("petpet", &[], &[], |text| text.contains("Give an image")).await?;
    run.tells("petpet", &[], &[("image", file("a.png", b"not a picture"))], |_| true).await?;
    run.tells("petpet", &[], &[("url", typed("file:///etc"))], |text| text.contains("https://")).await?;
    run.tells("friendcloud", &[], &[], |text| text == "Saved friends.png").await?;
    let saved = run.store.data().saved.clone();
    run.check("friendcloud saves a PNG", saved.len() == 1 && saved[0].1.starts_with(b"\x89PNG"), saved.len());
    run.tells("savegifs", &[], &[], |text| text == "Saved favorite-gifs.txt").await?;
    let saved = run.store.data().saved.clone();
    run.check("savegifs writes three links", saved[0].1.split(|byte| *byte == b'\n').count() == 3, &saved);
    run.tells("saveworkinggifs", &[], &[], |text| text == "Saved working-gifs.txt").await?;
    let saved = run.store.data().saved.clone();
    run.check("saveworkinggifs drops the dead one", saved[0].1 == b"https://gifs.example/a\nhttps://gifs.example/c", &saved);

    run.tells("track", &[], &[], |text| text.contains("Nothing is playing")).await?;
    let playing = |more: Json| json!({"activities": [{"name": "Spotify", "sync_id": "T1", "metadata": more}]}).to_string();
    for more in [json!({"album_id": "L1", "artist_ids": ["R1", "R2"]}), Json::Null] {
        let verdict = run.call("gateway-send-handler", "on-send", &[Val::U32(0), Val::U32(3), text(playing(more))], true).await?;
        run.check("presence goes out unchanged", matches!(&verdict, Val::Variant(kind, _) if kind == "keep"), &verdict);
    }
    run.sends("track", &[], |text| text == "https://open.spotify.com/track/T1").await?;
    run.sends("album", &hello, |text| text == "Hello there https://open.spotify.com/album/L1").await?;
    run.sends("artist", &[], |text| text == "https://open.spotify.com/artist/R1").await?;
    let sessions = json!([{"activities": [{"name": "Spotify", "sync_id": "T2"}]}]);
    let payload = hand(&mut run.store.as_context_mut(), "payload", Object::Payload(sessions))?;
    run.call("gateway-handler", "on-event", &[Val::U32(0), payload], false).await?;
    run.sends("track", &[], |text| text.ends_with("/T2")).await?;
    run.tells("album", &[], &[], |text| text.contains("hasn't said which album")).await?;
    run.sends("musiclink", &[("url", typed("https://s.example/1?v=2&t=9"))], |text| text == "https://song.link/https://s.example/1?v=2&t=9").await?;
    run.tells("musiclink", &[], &[("url", typed("https://s.example/none"))], |text| text.contains("doesn't know")).await?;

    run.tells("create-friend-invite", &[], &[], |text| text.contains("discord.gg/new") && text.contains("never expires")).await?;
    run.tells("view-friend-invites", &[], &[], |text| text.contains("discord.gg/abc> used 1 of 5, expires <t:1798761600:R>")).await?;
    run.tells("revoke-friend-invites", &[], &[], |text| text.contains("off")).await?;
    let writes = run.store.data().writes.clone();
    run.check("revoke deletes", writes.len() == 1 && writes[0].0 == "delete" && writes[0].1 == "/users/@me/invites", &writes);
    run.tells("inrole", &[], &[("role", id("role", 9))], |text| text.contains("<@2001> <@2002>")).await?;
    run.tells("refresh", &[], &[("user", id("user", 5))], |text| text.contains("lists 6 app")).await?;
    run.tells("refresh-commands", &[], &[], |text| text.contains("lists 4 app")).await?;
    run.store.data_mut().refusing = true;
    run.tells("view-friend-invites", &[], &[], |text| text.contains("doesn't allow")).await?;
    run.tells("friendcloud", &[], &[], |text| text.contains("doesn't allow")).await?;
    run.sends("nekos", &[], |_| true).await?;
    let shown = run.store.data().shown.clone();
    run.check("a refused message is reported", shown.iter().any(|text| text.contains("doesn't allow")), &shown);
    run.store.data_mut().refusing = false;

    run.tells("signature", &[], &[("value", flag(true))], |text| text.contains("Write it in")).await?;
    let on_send = [Val::U32(0), text("hi"), place()];
    let verdict = run.call("messages-handler", "on-send", &on_send, true).await?;
    run.check("no signature, no change", matches!(&verdict, Val::Variant(kind, _) if kind == "keep"), &verdict);
    run.store.data_mut().settings.insert("signature_text".to_owned(), typed("~ me"));
    let verdict = run.call("messages-handler", "on-send", &on_send, true).await?;
    run.check("signature added", matches!(&verdict, Val::Variant(_, Some(value)) if string(value) == "hi\n~ me"), &verdict);
    run.tells("signature", &[], &[], |text| text == "Signature off").await?;

    run.tells("spoiler", &[], &[], |text| text.contains("now spoilers")).await?;
    let body = hand(&mut run.store.as_context_mut(), "body", Object::Body(vec!["a.png".into(), "SPOILER_b.png".into()]))?;
    let at = run.store.data().objects.len() - 1;
    let verdict = run.call("discord-write-handler", "on-request", &[Val::U32(2), request("/channels/555/messages"), body], true).await?;
    let marked = matches!(&run.store.data().objects[at], Object::Body(files) if files == &["SPOILER_a.png", "SPOILER_b.png"]);
    run.check("files become spoilers", marked, &verdict);
    run.tells("spoiler", &[], &[], |text| text.contains("no longer")).await?;

    for (toggle, state) in [("global", "hidden"), ("channel", "shown"), ("guild", "hidden")] {
        run.tells("silent-typing", &[], &[("toggle", typed(toggle))], |text| text.starts_with(&format!("Your typing is {state}"))).await?;
        let body = hand(&mut run.store.as_context_mut(), "body", Object::Body(vec![]))?;
        let verdict = run.call("discord-write-handler", "on-request", &[Val::U32(1), request("/channels/555/typing"), body], true).await?;
        let want = if state == "hidden" { "drop" } else { "keep" };
        run.check(toggle, matches!(&verdict, Val::Variant(kind, _) if kind == want), &verdict);
    }
    run.tells("silent-typing", &[], &[("hide-others", flag(true))], |text| text.ends_with("Others' typing is hidden")).await?;

    let make = |name: &str, message: &str| [("name", typed(name)), ("message", typed(message))];
    run.tells("tags", &["list"], &[], |text| text.contains("No commands yet")).await?;
    run.tells("tags", &["create"], &make("greet", "Hi {{who}}, {{mood=nice}} \"day\"\nbye"), |text| text == "/greet is ready").await?;
    run.sends("greet", &[("who", typed("Ann"))], |text| text == "Hi Ann, nice \"day\"\nbye").await?;
    run.tells("greet", &[], &[("who", typed("Ann")), ("ephemeral", flag(true))], |text| text.starts_with("Hi Ann")).await?;
    run.tells("tags", &["create"], &make("greet", "Hey"), |text| text == "/greet is ready").await?;
    run.sends("greet", &[], |text| text == "Hey").await?;
    run.tells("tags", &["create"], &make("ping", "x"), |text| text.contains("already in this pack")).await?;
    run.tells("tags", &["create"], &make("two words", "x"), |text| text.contains("Names take")).await?;
    run.tells("tags", &["list"], &[], |text| text == "`/greet` Hey").await?;

    // A restart keeps what was saved.
    let storage = run.store.data().storage.clone();
    let mut again = Run::new(engine, component, Host { storage, ..Host::default() }).await?;
    again.call("lifecycle", "init", &[], true).await?;
    again.sends("greet", &[], |text| text == "Hey").await?;
    let typing = again.store.data().routes.iter().any(|(tag, _)| *tag == 1);
    again.check("silent typing survives a restart", typing, ());
    again.tells("tags", &["delete"], &[("name", typed("greet"))], |text| text == "/greet is gone").await?;
    let gone = !again.store.data().commands.contains_key("greet");
    again.check("a deleted command is gone", gone, ());

    let logs = run.store.data().logs.clone();
    run.check("no warnings", logs.is_empty(), &logs);
    if let Some(out) = out {
        std::fs::create_dir_all(&out)?;
        for (name, bytes) in &files {
            std::fs::write(out.join(name), bytes)?;
        }
    }
    println!("slowest: /{} at {:?}", run.slowest.1, run.slowest.0);
    println!("{} passed, {} failed", run.passed + again.passed, run.failed + again.failed);
    Ok(run.failed + again.failed == 0)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else { bail!("give the packed plugin") };
    let out = args.next().map(PathBuf::from);
    let mut config = Config::new();
    config.wasm_component_model_async(true).concurrency_support(true).max_wasm_stack(256 << 10).async_stack_size(2 << 20);
    let engine = Engine::new(&config)?;
    let component = Component::from_file(&engine, path)?;
    let picture = include_bytes!("../picture.png").to_vec();
    if !everything(&engine, &component, picture, out).await? {
        std::process::exit(1);
    }
    Ok(())
}
