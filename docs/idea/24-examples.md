# Examples

> **Design.** The programs named in [`green.txt`](../../scripts/programs/green.txt) run in the engine, and the gate keeps them so. The others are not there yet: `bin/programs <name>` says what stops one, a form [the status](README.md#what-runs) lists as refused, or a law of which no trace asked anything.

## Seats: pure logic, scenarios, laws

```slg
type Seat = Free | Held(by: Id[User], until: Time) | Sold(to: Id[User]);
type SeatNo = 1..=200;
state seats: Map[SeatNo, Seat];
const ana: Id[User] = Id(1);
const bob: Id[User] = Id(2);

@pre(base >= 0USD)
@post(0USD <= result <= base)
@cases((100USD, false, 13d) -> 100USD, (0.05USD, false, 14d) -> 0.04USD, (100USD, true, 30d) -> 72USD)
fn price(base: Money[USD], vip: Bool, early: Time) -> Money[USD] =
  (base * (if vip then 80% else 100%) * (if early >= 14d then 90% else 100%)).round(half_even);

fn open(s: Seat, t: Time) -> Bool = match s {
  Free => true;
  Held(_, until) => t >= until;
  Sold(_) => false;
}

@why("a buyer gets ten minutes to pay")
@uses(seats[n].write, clock.read)
@guard(open(seats[n], now()) else Taken)
pub rule hold(by: Id[User], n: SeatNo) -> Time = {
  let until = now() + 10min;
  seats[n] = Held(by, until);
  return until;
}

@uses(seats[n].write, clock.read)
@guard(seats[n].is(Held(by, until)) and now() < until else NotHeld)
pub rule buy(by: Id[User], n: SeatNo) = { seats[n] = Sold(by); }

@why("a hold that ran out goes back on sale without waiting for a buyer")
@uses(seats.write, clock.read)
@guard(seats[n].is(Held(_, until)) and now() >= until else NotLapsed)
rule release(n: SeatNo) = { seats[n] = Free; }

law sold_is_final(t: Trace[hold | buy | release], n: SeatNo) =
  t.steps.all(it.before[n].is(Sold(_)) implies it.after[n] == it.before[n]);

@why("a seat is sold to nobody but the one it is held for")
law only_its_holder_buys_a_seat(t: Trace[hold | buy | release]) =
  t.steps.all(s => s.event.is(buy(by, n)) and s.reply.is(Ok(_)) implies s.before[n].is(Held(by, _)));

law vip_never_pays_more(b: Money[USD] where self >= 0USD, e: Time) =
  price(b, true, e) <= price(b, false, e);

@given(clock.at(0s), seats[1] -> Free)
test ana_holds = {
  hold(ana, 1) -> 10min;
  hold(bob, 1) -> fail Taken;
}

@why("a seat nobody paid for goes back on sale")
@given(ana_holds)
test unpaid_hold_lapses = {
  clock.advance(10min);
  buy(ana, 1) -> fail NotHeld;
  hold(bob, 1) -> 20min;
  seats[1] -> Held(bob, 20min);
}

@given(ana_holds)
test a_held_seat_is_sold_once = {
  buy(bob, 1) -> fail NotHeld;
  buy(ana, 1);
  seats[1] -> Sold(ana);
  buy(ana, 1) -> fail NotHeld;
  hold(bob, 1) -> fail Taken;
}

@given(ana_holds)
test lapsed_hold_is_released = {
  release(1) -> fail NotLapsed;
  clock.advance(10min);
  release(1);
  seats[1] -> Free;
}
```

## Todo: a web feature

```slg
use web;

@access(id -> all)
entity User(@pii name: Text);

@why("a user tracks only their own work")
@tenant(owner)
@index(owner, done, due)
@access(owner -> all)
entity Task(
  owner: Id[User],
  @pii title: Text[1..=200],
  due: Option[Date] = none,
  done: Bool = false,
);

@access(by in User)
@uses(Task[Id.fresh()].write, random.read)
pub rule create(by: Id[User], title: Text[1..=200], due: Option[Date] = none) -> Id[Task] =
  Task.add(by, title: title, due: due);

@access(Task[id].owner == by)
@uses(Task[id].write)
@post(result.done)
pub rule complete(by: Id[User], id: Id[Task]) -> Task = {
  Task[id].done = true;
  return Task[id];
}

@live
@page(20)
pub query mine(by: Id[User]) -> List[Task] =
  Task.values.filter(it.owner == by and not it.done).sort(it.due);

@why("what can be pressed; who pressed it is never a part of it")
type Act = Create(title: Text, due: Option[Date]) | Complete(id: Id[Task]);

@why("does what was pressed, for whoever the session says it was")
@access(by in User)
@fails(NoTitle)
@uses(Task.write, random.read)
pub rule press(by: Id[User], act: Act) = {
  match act {
    Create(title, due) => {
      if not (title.size in 1..=200) { fail NoTitle; }
      create(by, title: title, due: due);
    }
    Complete(id) => { complete(by, id: id); }
  }
}

@at("/")
@access(by in User)
page Dashboard(by: Id[User], tasks: List[Task] = mine(by)) -> View[Act] = Column([
  Heading("Today"),
  Form("Add", press: Create("", due: none)),
  if tasks == [] then Words("Nothing due")
    else Column(tasks.map(Check(it.title, on: it.done, press: Complete(it.id)))),
]);

const ana: Id[User] = Id(1);

const bob: Id[User] = Id(2);

@given(User[ana] -> User(ana, name: "Ana"), User[bob] -> User(bob, name: "Bob"))
test signed_up = {
  assert ana in User and bob in User;
}

@given(signed_up)
test ana_works_through_her_page = {
  press(ana, act: Create("milk", due: none));
  let milk = mine(ana).first.id;
  assert web.acts(Dashboard(ana)) == [Create("", due: none), Complete(milk)];
  press(ana, act: Complete(milk));
  assert mine(ana) == [];
}

@why("bob's page does not show it, and that protects nothing: the rule does")
@given(signed_up)
test nobody_presses_for_another = {
  let milk = create(ana, title: "milk");
  assert not (Complete(milk) in web.acts(Dashboard(bob)));
  press(bob, act: Complete(milk)) -> fail NotFound;
  assert not Task[milk].done;
}

@why("a session may outlive its user")
@given(signed_up)
test whoever_is_no_user_adds_nothing = {
  create(Id(9), title: "milk") -> fail NotFound;
  press(Id(9), act: Create("milk", due: none)) -> fail NotFound;
  assert Task.size == 0;
}

@given(signed_up)
test what_is_gone_is_refused_by_name = {
  press(ana, act: Complete(Id(9))) -> fail NotFound;
  press(ana, act: Create("", due: none)) -> fail NoTitle;
}

@target(ultimate)
app Todo(rules: [press], pages: [Dashboard]);
```

A page is a value ([015](../decisions/015-a-page-is-a-value.md)), and so is what is pressed on it. A page that hides a button protects nothing: a client can send any `Act`. So `press` is given who pressed by the session, and the rule it calls asks for itself.

What laws over presses are for: take the line with `NoTitle` out, and the law of every entity, that a new row changes no other, finds it. On its way it presses `Create("")`, which breaks the claim of `create`: whoever sends the form empty would meet a crash and no answer.

A port without users, labels and `@post`, and with `Time` for `Date`, agrees in Rust, TypeScript, Ruby and C++: [`vocab-web-todo`](../../src/corpus/vocab-web-todo/todo.slg).

## Webhooks: tasks, retries, signing

```slg
use web;
use http;
use errors;
use jobs;
use postly.orgs;
use postly.posts;

const CAP: Int = 10;
const DISABLE_AFTER: Int = 10;
const TOPIC: Text = "post.published";
const HOOK: Url = url"https://hooks.example.com/postly/1";

@why("where an org hears about its posts: a handful of receivers, never a broadcast list")
@index(org, created)
entity Endpoint(
  org: Id[orgs.Org],
  url: Url,
  @secret secret: http.Secret,
  disabled: Option[Text] = none,
  created: Time,
);

@why("every attempt is a fact: appended, never updated")
@append
@unique(endpoint, seq)
@index(org, endpoint, seq)
entity Delivery(
  org: Id[orgs.Org],
  endpoint: Id[Endpoint],
  seq: Int where self >= 1,
  post: Id[posts.Post],
  attempt: Int,
  ok: Bool,
  said: Text,
  took: Time,
  streak: Int,
);

type Issued(id: Id[Endpoint], url: Url, @secret secret: http.Secret);

@status(409)
@fix("remove(org: {org}, id) as the org's owner frees a slot")
error LimitReached(org: Id[orgs.Org], limit: Int) =
  "org {org} already has {limit} webhook endpoints, the most one org may register";

@status(422)
@fix("add(org, url: 'https://hooks.example.com/postly'): a public https receiver")
error UrlRefused(reason: Text) = "the webhook receiver URL {reason}";

@status(404)
@fix("list the org's endpoints and pass one of their ids")
error NoEndpoint(id: Id[Endpoint]) = "no webhook endpoint {id} in the acting member's org";

@why("a URL the delivery screen refuses would dead-letter every publication and never be disabled")
@fails(UrlRefused)
fn screen(url: Url) = {
  if url.scheme != "https" {
    fail UrlRefused("is {url.scheme}: a signed delivery goes over https");
  }
  if not http.is_public(url.host) { fail UrlRefused("names a machine that only we could reach"); }
}

@why("the secret is answered here once and never readable again, so no agent surface")
@on(http.post("/webhooks/add"))
@uses(Endpoint[Id.fresh()].write, random.read, clock.read)
@access(orgs.administers(by, org: org) else Forbidden)
@guard(Endpoint.values.filter(it.org == org).size < CAP else LimitReached(org, limit: CAP))
@fails(UrlRefused)
pub rule add(by: Id[orgs.Member], org: Id[orgs.Org], url: Url) -> Issued = {
  screen(url);
  let secret = http.secret();
  let id = Endpoint.add(org, url: url, secret: secret, created: now());
  return Issued(id, url: url, secret: secret);
}

@why("revoking is the only remedy for a leaked secret")
@on(http.post("/webhooks/remove"))
@uses(Endpoint[id].write)
@access(orgs.administers(by, org: org) else Forbidden)
@guard(id in Endpoint and Endpoint[id].org == org else NoEndpoint(id))
pub rule remove(by: Id[orgs.Member], org: Id[orgs.Org], id: Id[Endpoint]) = {
  Endpoint.remove(id);
}

@why("announced in the publisher's own commit: a rolled-back publish tells nobody")
@on(posts.published)
rule announce(post: Id[posts.Post]) = {
  for e in Endpoint.values.filter(it.org == posts.Post[post].org and it.disabled == none) {
    deliver.start(post, endpoint: e.id);
  }
}

@why("retry and disabling are facts about one endpoint, so one delivery is one task")
@retry(8, backoff: exponential, on: Unreachable)
@within(30s)
@idempotent((post, endpoint))
@uses(
  http.call,
  posts.Post.read,
  Delivery[Id.fresh()].write,
  Endpoint[endpoint].write,
  clock.read,
  random.read,
)
@fails(Unreachable)
task deliver(post: Id[posts.Post], endpoint: Id[Endpoint]) = {
  if not (endpoint in Endpoint) or Endpoint[endpoint].disabled != none { return; }
  let e = Endpoint[endpoint];
  let began = now();
  let said = match try_call(http.call(
    e.url,
    body: posts.Post[post].title,
    headers: Map("topic" -> TOPIC, "post" -> post.text),
    sign: Some(e.secret),
  )) {
    Ok(reply) => if reply.ok() then "ok" else "status {reply.status}";
    Err(_) => "no answer";
  }
  record(endpoint, post: post, attempt: run.attempt, said: said, took: now() - began);
  if said != "ok" { fail Unreachable; }
}

@why("the streak is stored on the row, so the next attempt reads one row, not the history")
@idempotent((endpoint, post, attempt))
@uses(Delivery[Id.fresh()].write, Endpoint[endpoint].write, random.read)
rule record(endpoint: Id[Endpoint], post: Id[posts.Post], attempt: Int, said: Text, took: Time) = {
  if not (endpoint in Endpoint) { return; }
  let mine = Delivery.values.filter(it.endpoint == endpoint).sort(it.seq);
  let ok = said == "ok";
  let streak = if ok then 0 else (mine.last.streak else 0) + 1;
  Delivery.add(
    Endpoint[endpoint].org,
    endpoint: endpoint,
    seq: mine.size + 1,
    post: post,
    attempt: attempt,
    ok: ok,
    said: said,
    took: took,
    streak: streak,
  );
  if streak == DISABLE_AFTER {
    Endpoint[endpoint].disabled = Some("{streak} consecutive failures");
  }
}

law cap_holds(t: Trace[add | remove], org: Id[orgs.Org]) =
  t.states.all(s => s.Endpoint.values.filter(it.org == org).size <= CAP);

law seq_counts_from_one(t: Trace[deliver | record], e: Id[Endpoint]) =
  t.states.all(s => s.Delivery.values.filter(it.endpoint == e).map(it.seq).sort(it)
    == (1..=s.Delivery.values.filter(it.endpoint == e).size).list);

@why("a post goes to the receivers of the org that wrote it, and nobody else learns of it")
@given(orgs.seeded)
law an_org_hears_of_its_own_posts(t: Trace[add | posts.write | posts.publish]) =
  t.states.all(s => s.Delivery.values.all(it.org == s.Post[it.post].org));

@given(orgs.seeded)
test refuses_what_only_we_could_reach = {
  for u in [
    url"http://hooks.example.com/",
    url"https://169.254.169.254/",
    url"https://10.0.0.7/",
    url"https://[::1]/",
    url"https://localhost/",
  ] {
    add(orgs.ada, org: orgs.acme, url: u) -> fail UrlRefused;
  }
  assert Endpoint.size == 0;
}

@given(orgs.seeded)
test eleventh_is_refused = {
  for n in 1..=CAP { add(orgs.ada, org: orgs.acme, url: HOOK); }
  add(orgs.ada, org: orgs.acme, url: HOOK) -> fail LimitReached;
}

@given(orgs.seeded)
test only_an_administrator_registers_and_revokes = {
  add(orgs.bruno, org: orgs.acme, url: HOOK) -> fail Forbidden;
  let e = add(orgs.ada, org: orgs.acme, url: HOOK);
  remove(orgs.bruno, org: orgs.acme, id: e.id) -> fail Forbidden;
  remove(orgs.mara, org: orgs.tinta, id: e.id) -> fail NoEndpoint;
  remove(orgs.ada, org: orgs.acme, id: e.id);
  remove(orgs.ada, org: orgs.acme, id: e.id) -> fail NoEndpoint;
}

@given(orgs.seeded, http.reply(503))
test disables_once_and_stops_sending = {
  let e = add(orgs.ada, org: orgs.acme, url: HOOK);
  let post = posts.write(orgs.acme, title: "hello");
  for i in 1..=DISABLE_AFTER { deliver(post, endpoint: e.id) -> fail Unreachable; }
  assert Endpoint[e.id].disabled == Some("{DISABLE_AFTER} consecutive failures");
  deliver(post, endpoint: e.id);
  assert http.calls.size == DISABLE_AFTER;
}

@given(orgs.seeded)
test an_outage_is_tried_through = {
  let e = add(orgs.ada, org: orgs.acme, url: HOOK);
  net.drop(2);
  posts.publish(posts.write(orgs.acme, title: "hello"));
  tasks.drain();
  assert Delivery.values.sort(it.seq).map((it.attempt, it.streak)) == [(1, 1), (2, 2), (3, 0)];
  assert http.calls.all(
    it.verifies(e.secret) and it.headers["topic"] == TOPIC and it.body == "hello",
  );
}

@given(orgs.seeded)
test a_disabled_one_hears_nothing = {
  let post = posts.write(orgs.acme, title: "hello");
  let gone = add(orgs.ada, org: orgs.acme, url: url"https://hooks.example.com/postly/2");
  add(orgs.ada, org: orgs.acme, url: HOOK);
  for i in 1..=DISABLE_AFTER {
    record(gone.id, post: post, attempt: i, said: "no answer", took: 1s);
  }
  posts.publish(post);
  tasks.drain();
  assert http.calls.map(it.url) == [HOOK];
}

@target(ultimate)
app Webhooks(rules: [add, remove, announce, deliver]);
```

It leans on two small modules of the same program, whose first lines name their files:

```slg
// postly/orgs.slg: who writes for an organisation, and who may speak for it.
pub type Org(name: Text);
pub type Member(org: Id[Org], admin: Bool = false);

pub state members: Map[Id[Member], Member];

pub const acme: Id[Org] = Id(1);
pub const tinta: Id[Org] = Id(2);
pub const ada: Id[Member] = Id(1);
pub const bruno: Id[Member] = Id(2);
pub const mara: Id[Member] = Id(3);

pub fn administers(by: Id[Member], org: Id[Org]) -> Bool =
  by in members and members[by] == Member(org, admin: true);

@given(
  members -> Map(
    ada -> Member(acme, admin: true),
    bruno -> Member(acme),
    mara -> Member(tinta, admin: true),
  ),
)
test seeded = {
  assert administers(ada, org: acme)
    and not administers(bruno, org: acme)
    and not administers(mara, org: acme);
}
```

```slg
// postly/posts.slg: a post is written, and then published once.
use web;
use postly.orgs;

pub entity Post(org: Id[orgs.Org], title: Text, live: Bool = false);

pub event published(post: Id[Post]);

@why("nobody reads it yet")
@uses(Post[Id.fresh()].write, random.read)
pub rule write(org: Id[orgs.Org], title: Text) -> Id[Post] = Post.add(org, title: title);

@why("whoever listens hears of it once, and only if it is published")
@uses(Post[id].write, published.emit)
@guard(not Post[id].live else Published)
pub rule publish(id: Id[Post]) = {
  Post[id].live = true;
  published.emit(id);
}

test nobody_hears_of_it_twice = {
  let post = write(orgs.acme, title: "hello");
  publish(post);
  publish(post) -> fail Published;
}
```

A receiver that is down costs its own deliveries and nobody else's: one delivery is one task, with its own tries. `add` hands out the secret once, `@secret` keeps it out of everything else, and `sign:` lets the receiver tell who called. `http.is_public` reads the host as it is written; a name can lead inside all the same, so an app asks once more, of the address that it connects to.

## Game movement

```slg
use game;

component Pos(x: Float[m], y: Float[m]);
component Vel(x: Float[m/s] = 0[m/s], y: Float[m/s] = 0[m/s]);
component Grounded(on: Bool);

const GRAVITY: Float[m/s²] = 9.81[m/s²];
const STEP: Float[s] = 1[s] / 60;
const ball: Id[Entity] = Id(1);

@on(tick(60Hz))
@within(0.5ms, per: 10_000)
@alloc(none)
@post(pos.y >= 0m)
system movement(pos: mut Pos, vel: mut Vel, g: Grounded) = {
  if not g.on { vel.y = vel.y - GRAVITY * STEP; }
  pos.x = pos.x + vel.x * STEP;
  pos.y = (pos.y + vel.y * STEP).max(0m);
}

law no_tunnelling(t: Trace[movement]) = t.states.all(s => s.Pos.values.all(it.y >= 0m));

@given(Pos[ball] -> Pos(0m, y: 10m), Vel[ball] -> Vel(), Grounded[ball] -> Grounded(false))
test falls_one_second = {
  for _ in 1..=60 { movement(); }
  assert Pos[ball].y in 5.01m ± 0.1m;
}
```

A place is its two fields and each is moved by itself, because `+` on a record would be a second meaning of `+` that a reader has to look up ([03](03-types-and-claims.md#limits)). A thing in the world is an `Id[Entity]`, and what it is made of are the components that have a row for it, so a test gives the rows and asks for them like those of any map.

What is noted on a system holds for each thing it is done to ([`libs/game`](../../libs/game/README.md)): `@post` and `@alloc(none)` are checked, and `@within(0.5ms, per: 10_000)` is stated: ten thousand things take no longer than that together.

## Kubernetes service

```slg
use infra;

@replicas(least: 2, most: 20)
@scale(percent: 70)
@carries(100)
@cpu(least: 0.25, most: 1.0)
@memory(least: 256MiB, most: 512MiB)
@ready(notice: 10s, start: 20s)
@drain(30s)
@slo(availability: 99.9%, over: 30d)
service Api(image: Text = "api", @secret db: Url, port: 1..=65_535 = 8080);

network Edge = [("internet", "gateway"), ("gateway", Api.name), (Api.name, "postgres")];

law no_direct_db =
  Edge.paths("internet", to: "postgres").all(Api.name in it);

@given(Cluster(nodes: 3, load: 500))
test survives_node_loss = {
  assert Api.pods() == 8;
  cluster.kill(node: 1);
  clock.advance(60s);
  assert Api.failing(over: 60s) == 6.25%;
  assert Api.failing(over: 50s) == 0%;
  assert Api.holds_slo();
}

@why("a new version of the machine: what is under way there is ended first")
@given(Cluster(nodes: 3, load: 500, takes: 2s))
test nobody_notices_a_node_that_is_retired = {
  clock.advance(60s);
  cluster.retire(node: 1);
  clock.advance(60s);
  assert Api.failing(over: 2min) == 0%;
}

@target(k8s)
app Shop(services: [Api], networks: [Edge]);
```

What a lost node costs is easy to guess wrong. `Api.failing(over: 60s) < 0.1%` looks modest, and it is false: three of eight pods stood on that node, and until somebody notices, after 10 s, they are asked and do not answer. That is 37.5% of the requests for 10 s, 6.25% of the minute. To get under 0.1% a dead pod has to be noticed within 160 ms, or a pod may be one of 167, each on a node of its own.

A node that is taken away on purpose is another matter: nobody asks its pods any more, and `@drain` lets them end what they have begun. One that dies ends nothing.

A month may bear it all the same: `@slo` promises 99.9% of thirty days, which leaves 43 minutes in which nobody is answered. Nothing here measures a latency, so none is promised. `@cpu` and `@memory` are said for the cluster and change nothing in a test.

## PID controller

```slg
use control;

type Duty = -100%..=100%;
const KP: Float[s/rad] = 0.004[s/rad];
const KI: Float[1/rad] = 0.06[1/rad];
const KD: Float[s²/rad] = 0.00001[s²/rad];

type Memory(i: Float[rad] = 0rad, last: Float[rad/s] = 0[rad/s]);

@why("the motor must not overshoot into the end stop")
@period(10ms)
@within(200us)
@alloc(none)
controller Speed(
  want: Float[rad/s],
  measured: Float[rad/s],
  temp: Float[K],
  m: Memory = Memory(),
) -> (Duty, Memory) = {
  if temp > 80°C { return (0%, Memory()); }
  let dt = Speed.period;
  let e = want - measured;
  let u = KP * e + KI * m.i + KD * (e - m.last) / dt;
  let out = u.clamp(-100%, hi: 100%);
  return (out, Memory(if out == u then m.i + e * dt else m.i, last: e));
}

type Motor(
  k: 280[rad/s]..=320[rad/s],
  tau: 40ms..=60ms,
  w: Float[rad/s] = 0[rad/s],
  temp: Float[K] = 293K,
  duty: Duty = 0%,
);

@why("w' = (k * duty - w) / tau")
fn turning(m: Motor) -> Float[rad/s²] = (m.k * m.duty - m.w) / m.tau;

fn run(motor: Motor, want: Float[rad/s]) -> List[control.Sample[Motor]] = control.simulate(
  motor,
  memory: Memory(),
  control: (p, m) => Speed(want, measured: p.w, temp: p.temp, m: m),
  act: (p, duty) => p.with(duty: duty),
  slope: p => turning(p),
  along: (p, d, dt) => p.with(w: p.w + d * dt),
  every: Speed.period,
  span: 2s,
);

law settles(k: 280[rad/s]..=320[rad/s], tau: 40ms..=60ms, r: 1[rad/s]..=250[rad/s]) =
  run(Motor(k: k, tau: tau), want: r).all(it.at < 1s or it.plant.w in r ± 2%);

law no_overshoot(k: 280[rad/s]..=320[rad/s], tau: 40ms..=60ms, r: 0[rad/s]..=250[rad/s]) =
  run(Motor(k: k, tau: tau), want: r).all(it.plant.w <= r * 101%);

law hot_is_off(r: 0[rad/s]..=250[rad/s], w: 0[rad/s]..=320[rad/s], temp: 354K..=500K) =
  Speed(r, measured: w, temp: temp, m: Memory()) == (0%, Memory());

@target(cortex_m4)
app Drive(rules: [Speed.sample]);
```

What the controller remembers is a value: it is given a `Memory` and gives the next one back, so a law can run it. A `mut` parameter would need a place to lend, and a law has none. `k` and `tau` are parameters of the laws, so each holds for every motor of the series and a counterexample names the motor. `settles` starts at 1 rad/s, because 2% of the smallest set points is less than a `Float` can tell apart. That a hot motor gets no current is a branch of the controller, where a law sees it.

`Speed.sample` is the rule that a platform calls once a period; it keeps the memory in between ([`libs/control`](../../libs/control/README.md)). All of this runs in the engine, where `@alloc(none)` is checked and `@within` is stated: nothing there measures it, and no printer has a Cortex-M4.

## Kernel page allocator

```slg
use kernel;

const FRAMES: Int = 128;                                   // a multiple of 64, or the last word hands out more
type Frame = kernel.Addr where self mod 4KiB == 0;
state used: kernel.Bitmap[FRAMES];

fn frame_at(n: 0..<128) -> Frame = u64(n) * 4KiB;
fn index_of(f: Frame) -> Int = f.div(4KiB, floor).int;

@why("boot CPU only; SMP needs a lock")
@uses(used.write, irq.off)
@fails(OutOfMemory)
@post(not old(used).test(index_of(result)), used.count() == old(used).count() + 1)
@within(2us)
@alloc(none)
pub rule alloc() -> own Frame = machine {
  let word = used.words.position(it != 0xFFFF_FFFF_FFFF_FFFF) else fail OutOfMemory;
  let bit = used.words[word].invert().trailing_zeros();
  used.words[word] = used.words[word] bor (1u64 shl bit);
  return frame_at(word * 64 + bit);
}

@uses(used.write, irq.off)
pub rule release(f: own Frame) = machine { used.clear(index_of(f)); }

law never_shared(t: Trace[alloc | release]) =
  t.states.all(s => s.live(Frame).distinct().size == s.live(Frame).size);

law conserved(t: Trace[alloc | release]) = t.states.all(s => s.used.count() == s.live(Frame).size);

@why("without it a lawful world may hold a frame whose bit is clear, and alloc hands it out again")
law marked(t: Trace[alloc | release]) = t.states.all(s => s.live(Frame).all(f => s.used.test(index_of(f))));
```

## B-tree page and WAL

One leaf page, a log before it, and the rule that decides when a page may be written. The page is 8 KiB on the disk and a record in the program: `layout` gives `encode` and `decode`, and `decode` of bytes that are no page fails.

```slg
use storage;

type TxId = u64;
type PageId = u64;
type Lsn = u64;

// A key and a value with their sizes before them, and what stands behind them.
layout Cell(klen: u16, vlen: u16, key: Bytes[klen], value: Bytes[vlen], rest: Rest);

@size(8KiB)
@endian(little)
layout Page(
  crc: u32,
  kind: u8 where self in [1, 2],
  _: u8,
  nslots: u16,
  lsn: Lsn,
  slots: Array[u16, nslots],
  heap: Rest,
) {
  law fits(p: Page) = 16B + p.nslots.int * 2B + p.heap.size == 8KiB;
  law codec(p: Page) = Page.decode(p.encode()) == p;

  @why("a slot says how far before the end of the page its cell begins, so a new slot moves none of them")
  fn cell(p: Page, slot: u16) -> Cell = Cell.decode(p.heap.drop(p.heap.size - slot.int));

  fn cells(p: Page) -> List[Cell] = p.slots.map(s => p.cell(s));
  fn keys(p: Page) -> List[Bytes] = p.cells().map(it.key);
  fn get(p: Page, key: Bytes) -> Option[Bytes] = match p.cells().find(it.key == key) {
    Some(c) => Some(c.value);
    none => none;
  }

  fn used(p: Page) -> Int = p.slots.map(it.int).max() else 0;
  fn has_room(p: Page, key: Bytes, value: Bytes) -> Bool =
    p.used() + 4B + key.size + value.size + 2B <= p.heap.size;

  @guard(p.has_room(key, value) else PageFull)
  rule insert(p: mut Page, key: Bytes, value: Bytes) = {
    let new = Cell(u16(key.size), vlen: u16(value.size), key: key, value: value, rest: b"").encode();
    let had = p.used();
    let at = u16(had + new.size);
    let slots = p.slots.filter(p.cell(it).key < key) + [at] + p.slots.filter(p.cell(it).key > key);
    let free = p.heap.size + (p.slots.size - slots.size) * 2B - at.int;
    let heap = p.heap.take(free) + new + p.heap.drop(p.heap.size - had);
    p = p.with(nslots: u16(slots.size), slots: slots, heap: heap);
  }
}

type Entry = Put(tx: TxId, page: PageId, key: Bytes, value: Bytes) | Commit(tx: TxId);
log Wal(entry: Entry);

state cache: Map[PageId, Page];
state disk: Map[PageId, Bytes];
state writers: Map[PageId, Set[TxId]];                    // since the page was last on disk
state acked: Set[TxId];
state lost: Set[TxId];                                    // what was under way when the power went

const BLANK: Page = Page(0, kind: 1, nslots: 0, lsn: 0, slots: [], heap: zeros(8KiB - 16B));

fn zeros(n: 0..=8KiB) -> Bytes = {
  var out = b"\x00";
  while out.size < n { out = out + out; }
  return out.take(n);
}

// A page has the number of the last entry that changed it: what the log says up to that one, it has.
rule write(id: PageId, key: Bytes, value: Bytes, lsn: Lsn) = {
  if not (id in cache) { cache[id] = if id in disk then Page.decode(disk[id]) else BLANK; }
  if cache[id].lsn < lsn {
    cache[id].insert(key, value);
    cache[id].lsn = lsn;
  }
}

fn is_over(tx: TxId) -> Bool = tx in acked or tx in lost;

@why("what is written is on its way to the log before a page has it")
@uses(Wal.synced.read, Wal.tail.write, acked.read, lost.read, cache[id].write, disk.read, writers[id].write)
@guard(not is_over(tx) else Ended)
@fails(PageFull, BadLayout)
@post(cache[id].lsn == result, cache[id].get(key) == Some(value))
pub rule put(tx: TxId, id: PageId, key: Bytes, value: Bytes) -> Lsn = {
  let lsn = u64(Wal.push(Put(tx, page: id, key: key, value: value)));
  write(id, key: key, value: value, lsn: lsn);
  writers[id] = (writers[id] else Set()) + Set(tx);
  return lsn;
}

@why("whoever is told that it is done has it on the disk")
@uses(Wal.synced.write, Wal.tail.write, acked[tx].write, lost.read)
@guard(not is_over(tx) else Ended)
pub rule commit(tx: TxId) = {
  Wal.push(Commit(tx));
  Wal.sync();
  acked.insert(tx);
}

@why("no page on the disk is ahead of the log, and none has what may still be undone")
@uses(Wal.synced.read, acked.read, cache[id].write, disk[id].write, writers[id].write)
@guard(cache[id].lsn.int <= Wal.synced.size else WalFirst, (writers[id] else Set()).all(it in acked) else Pinned)
pub rule evict(id: PageId) = {
  disk[id] = cache[id].encode();
  cache.remove(id);
  writers.remove(id);
}

@why("the power goes: what was only in memory is lost, and what was committed is done again unless its page has it")
rule restart(more: 0..=9) = {
  Wal.power_off(more);
  for open in writers.values { lost = lost + open.filter(not (it in acked)); }
  cache = Map();
  writers = Map();
  var lsn = 0;
  for row in Wal.synced {
    lsn = lsn + 1;
    if row.entry.is(Put(tx, page, key, value)) and is_done(tx) {
      write(page, key: key, value: value, lsn: u64(lsn));
    }
  }
}

fn is_done(tx: TxId) -> Bool = Wal.synced.any(it.entry == Commit(tx));

// What the log says of a key: the last value that a transaction which is done has written.
fn last(log: List[Entry], id: PageId, key: Bytes) -> Option[Bytes] = {
  var found: Option[Bytes] = none;
  for e in log {
    if e.is(Put(tx, page, k, value)) and page == id and k == key and Commit(tx) in log { found = Some(value); }
  }
  return found;
}

fn agree(log: List[Entry], on: Map[PageId, Page]) -> Bool =
  on.entries.all(p => p.value.cells().all(c => last(log, id: p.key, key: c.key) == Some(c.value)))
    and log.all(e => e.is(Put(_, page, key, _)) implies (on[page].get(key) else none) == last(log, id: page, key: key));

@given(acked -> Set())
@why("whoever was told that a transaction is done finds it in the log, whatever happened since")
law durable(t: Trace[put | commit | evict | restart]) =
  t.states.all(s => s.acked.all(tx => s.Wal.synced.any(it.entry == Commit(tx))));

@given(acked -> Set())
@why("who is told that a transaction is done has all of it, also where the power went while it was under way")
law whole(t: Trace[put | commit | evict | restart]) =
  t.steps.all(s => s.event.is(put(tx, id, key, value)) and s.reply.is(Ok(_)) and tx in t.states.last.acked implies
    t.states.last.Wal.synced.any(it.entry == Put(tx, page: id, key: key, value: value)));

@given(acked -> Set())
@why("after a power cut the pages are what the log says: all that was done, and nothing that was not")
law restored(t: Trace[put | commit | evict | restart]) =
  t.steps.all(s => s.event.is(restart(_)) implies
    agree(s.after.Wal.synced.map(it.entry), on: pages(s.after.disk, kept: s.after.cache)));

fn pages(written: Map[PageId, Bytes], kept: Map[PageId, Page]) -> Map[PageId, Page] = {
  var all: Map[PageId, Page] = Map();
  for p in written.entries { all[p.key] = Page.decode(p.value); }
  for p in kept.entries { all[p.key] = p.value; }
  return all;
}

@given(acked -> Set())
law sorted(t: Trace[put | commit | evict | restart]) =
  t.states.all(s => s.cache.values.all(p => p.keys() == p.keys().sort(it)));

@why("a page that left the memory is on the disk, and comes back with all that was in it")
test a_page_goes_and_comes_back = {
  put(1, id: 7, key: b"a", value: b"old");
  put(1, id: 7, key: b"a", value: b"new");
  evict(7) -> fail WalFirst;
  commit(1);
  put(1, id: 7, key: b"b", value: b"late") -> fail Ended;
  evict(7);
  assert not (7 in cache) and Page.decode(disk[7]).keys() == [b"a"];
  put(2, id: 7, key: b"b", value: b"more");
  assert cache[7].get(b"a") == Some(b"new") and cache[7].keys() == [b"a", b"b"];
}

test the_power_goes_while_somebody_writes = {
  put(1, id: 7, key: b"a", value: b"done");
  commit(1);
  put(2, id: 7, key: b"b", value: b"half");
  commit(3);
  evict(7) -> fail Pinned;
  restart(0);
  assert cache[7].get(b"a") == Some(b"done") and cache[7].get(b"b") == none;
  put(2, id: 7, key: b"c", value: b"half") -> fail Ended;
  evict(7);
}
```

Without the line `Wal.sync();`, `durable` is false: the transaction that somebody was told is done is not on the disk. Without the second guard of `evict`, `restored` is: a page on the disk has what may still be undone. Without `lost`, `whole` is: somebody goes on behind a power cut and commits what is half gone. The same program with pages of 512 bytes, which fill, is [`vocab-storage-pages`](../../src/corpus/vocab-storage-pages/main.slg) of the corpus.

## Rate limiter: a window that slides

```slg
const MOST: Int = 5;
const WINDOW: Time = 1min;

state recent: Map[Id[Client], List[Time]];

const ana: Id[Client] = Id(1);
const bob: Id[Client] = Id(2);

fn still_counts(calls: List[Time], at: Time) -> List[Time] = calls.filter(it + WINDOW > at);

@why("a client that asks too often is told so, before it costs anybody anything")
@uses(recent[by].write, clock.read)
@guard(still_counts(recent[by] else [], at: now()).size < MOST else TooMany)
pub rule ask(by: Id[Client]) = {
  recent[by] = still_counts(recent[by] else [], at: now()) + [now()];
}

@why("the window slides: whichever minute somebody looks at, it has no more than five")
law five_in_any_minute(t: Trace[ask], by: Id[Client]) = {
  let let_in = t.steps.filter(it.event.by == by and it.reply.is(Ok(_))).map(it.at);
  return let_in.all(end => let_in.filter(end - WINDOW < it <= end).size <= MOST);
}

@why("nothing is kept that no longer counts, or the list would grow for ever")
law it_forgets(t: Trace[ask]) =
  t.steps.all(s => s.reply.is(Ok(_)) implies s.after[s.event.by].size <= MOST);

@given(clock.at(59s))
test a_full_minute_begins_nothing_anew = {
  for _ in 1..=MOST { ask(ana); }
  ask(ana) -> fail TooMany;
  ask(bob);
  clock.advance(1s);
  ask(ana) -> fail TooMany;
  clock.advance(59s);
  ask(ana);
}
```

Without the line `@guard(still_counts(recent[by] else [], at: now()).size < MOST else TooMany)`, `five_in_any_minute` is false: a sixth call is let through. A counter that starts again every full minute is the usual mistake: it lets ten calls through in two seconds, five before the minute and five after it. The test begins one second before a full minute, so it finds that every time; the random traces of the law find it only with some seeds.

## Shopping cart: stock that is held

```slg
type Count = Int where self >= 1;
type Line(by: Id[User], item: Id[Item]);

state stock: Map[Id[Item], Int where self >= 0];
state carts: Map[Line, Count];
state sold: Map[Id[Item], Count];

const ana: Id[User] = Id(1);
const bob: Id[User] = Id(2);
const lamp: Id[Item] = Id(7);

@why("what lies in a cart is nobody else's to buy")
@uses(stock[item].write, carts[Line(by, item: item)].write)
@guard((stock[item] else 0) >= n else SoldOut)
pub rule put(by: Id[User], item: Id[Item], n: Count) = {
  let line = Line(by, item: item);
  stock[item] = stock[item] - n;
  carts[line] = (carts[line] else 0) + n;
}

@why("what somebody puts back can be bought again")
@uses(stock[item].write, carts[Line(by, item: item)].write)
@guard(Line(by, item: item) in carts else NotInCart)
pub rule put_back(by: Id[User], item: Id[Item]) = {
  let line = Line(by, item: item);
  stock[item] = (stock[item] else 0) + carts[line];
  carts.remove(line);
}

@why("a cart is paid as a whole, and is empty then")
@uses(carts.write, sold.write)
@guard(carts.keys.any(it.by == by) else Empty)
pub rule pay(by: Id[User]) = {
  for e in carts.entries.filter(it.key.by == by) {
    sold[e.key.item] = (sold[e.key.item] else 0) + e.value;
    carts.remove(e.key);
  }
}

@why("each lamp is on the shelf, in one cart or sold: none is lost, and none is there twice")
law every_piece_is_somewhere(t: Trace[put | put_back | pay], item: Id[Item]) =
  t.states
    .map(w => (w.stock[item] else 0)
      + (w.sold[item] else 0)
      + w.carts.entries.filter(it.key.item == item).sum(it.value))
    .distinct().size == 1;

@given(stock -> Map(lamp -> 2))
test the_last_two = {
  put(ana, item: lamp, n: 2);
  put(bob, item: lamp, n: 1) -> fail SoldOut;
  put_back(ana, item: lamp);
  put(bob, item: lamp, n: 1);
  pay(bob);
  pay(bob) -> fail Empty;
  assert stock[lamp] == 1 and sold[lamp] == 1 and carts == Map();
}
```

Without the line `carts.remove(line);`, `every_piece_is_somewhere` is false: what was put back is on the shelf and in the cart. The law says nothing of `put`, `put_back` or `pay`; it counts pieces, so it holds a rule that somebody adds later to the same.

## Booking calendar: no room twice

```slg
use web;

@why("from the evening of `from` to the morning of `until`")
entity Booking(room: Id[Room], by: Id[User], from: Date, until: Date);

const ana: Id[User] = Id(1);
const bob: Id[User] = Id(2);
const blue: Id[Room] = Id(1);
const green: Id[Room] = Id(2);
const JULY: Date = date"2027-07-01";

fn is_in(b: Booking, room: Id[Room], from: Date, until: Date) -> Bool =
  b.room == room and b.from < until and from < b.until;

fn is_free(room: Id[Room], from: Date, until: Date, but: Option[Id[Booking]] = none) -> Bool =
  not Booking.values.any(but != Some(it.id) and is_in(it, room: room, from: from, until: until));

@why("a room is let once for each night")
@access(true)
@uses(Booking[Id.fresh()].write, random.read)
@guard(from < until else NoNight)
@guard(is_free(room, from: from, until: until) else Taken)
pub rule book(by: Id[User], room: Id[Room], from: Date, until: Date) -> Id[Booking] =
  Booking.add(room, by: by, from: from, until: until);

@why("plans change, and the nights that somebody has are not in their own way")
@access(id in Booking and Booking[id].by == by)
@uses(Booking[id].write)
@guard(from < until else NoNight)
@guard(is_free(Booking[id].room, from: from, until: until, but: Some(id)) else Taken)
pub rule move(by: Id[User], id: Id[Booking], from: Date, until: Date) = {
  Booking[id] = Booking[id].with(from: from, until: until);
}

@why("whichever rule wrote them")
law nobody_shares_a_room(t: Trace[Booking]) =
  t.states.all(w => w.Booking.values.all(a =>
    w.Booking.values.filter(is_in(it, room: a.room, from: a.from, until: a.until)) == [a]));

test one_guest_leaves_as_the_next_arrives = {
  let hers = book(ana, room: blue, from: JULY, until: JULY + 3);
  book(bob, room: blue, from: JULY + 2, until: JULY + 4) -> fail Taken;
  book(bob, room: blue, from: JULY + 3, until: JULY + 4);
  book(bob, room: green, from: JULY, until: JULY + 3);
  move(ana, id: hers, from: JULY + 1, until: JULY + 3);
  book(bob, room: blue, from: JULY, until: JULY + 1);
  move(ana, id: hers, from: JULY + 1, until: JULY + 4) -> fail Taken;
  move(bob, id: hers, from: JULY, until: JULY + 1) -> fail NotFound;
}
```

Without the line `@guard(is_free(Booking[id].room, from: from, until: until, but: Some(id)) else Taken)`, `nobody_shares_a_room` is false. That is the rule that is forgotten: `book` asks whether the nights are free, and moving a booking takes nights as well. The law is about `Trace[Booking]`, every rule that writes the rows, so it asks the next one too.

## Feature flag: a rollout that never takes back

```slg
state shares: Map[Text, 0..=100];

@why("a user stands at the same place each time, and at another one for another flag")
fn place(flag: Text, user: Id[User]) -> 0..=99 =
  "{flag} {user}".bytes.list.fold(7, (n, b) => (n * 31 + b.int) mod 1_000_003) mod 100;

@why("a flag that nobody knows is off")
fn is_on(flag: Text, user: Id[User]) -> Bool = place(flag, user: user) < (shares[flag] else 0);

@why("more and more users get it, and nobody loses it on the way")
@uses(shares[flag].write)
@guard(to > (shares[flag] else 0) else Narrower)
pub rule widen(flag: Text, to: 0..=100) = {
  shares[flag] = to;
}

@why("when it goes wrong it is off for everybody at once")
@uses(shares[flag].write)
pub rule stop(flag: Text) = {
  shares.remove(flag);
}

law who_has_it_keeps_it(t: Trace[widen], flag: Text, user: Id[User]) =
  t.steps.all(s => place(flag, user: user) < (s.before.shares[flag] else 0) implies
    place(flag, user: user) < (s.after.shares[flag] else 0));

test a_tenth_and_then_everybody = {
  widen("dark", to: 10);
  assert (1..=1000).filter(is_on("dark", user: Id(it))).size in 80..=120;
  widen("dark", to: 5) -> fail Narrower;
  widen("dark", to: 100);
  assert (1..=1000).all(is_on("dark", user: Id(it)));
  stop("dark");
  assert not (1..=1000).any(is_on("dark", user: Id(it)) or is_on("light", user: Id(it)));
}
```

Without the line `@guard(to > (shares[flag] else 0) else Narrower)`, `who_has_it_keeps_it` is false. Drawing a random number for each request, as in `random.int(0..=99) < 10`, gives a tenth of the requests the new page and every user both: `place` is a function of the user, and the law could not be written of the other.

## Audit log: a change shows

```slg
type Entry(who: Id[User], did: Text, before: Int);

state log: List[Entry];

const ana: Id[User] = Id(1);

@why("a mark of an entry and, by its `before`, of all that stand before it")
fn mark(e: Entry) -> Int =
  "{e}".bytes.list.fold(1, (n, b) => (n * 257 + b.int) mod 2_305_843_009_213_693_951);

fn mark_of(entries: List[Entry]) -> Int = if entries == [] then 0 else mark(entries.last);

fn with_next(entries: List[Entry], who: Id[User], did: Text) -> List[Entry] =
  entries + [Entry(who, did: did, before: mark_of(entries))];

@why("what was done is written down once; the mark is given to somebody who does not keep the log")
@uses(log.write)
pub rule note(by: Id[User], did: Text) -> Int = {
  log = with_next(log, who: by, did: did);
  return mark_of(log);
}

@why("whether this is the log that had this mark")
fn is_whole(entries: List[Entry], seal: Int) -> Bool = {
  if mark_of(entries) != seal { return false; }
  return (0..<entries.size).all(i => entries[i].before == mark_of(entries.take(i)));
}

@why("an entry stays as it is and where it is, whichever rule comes")
law nothing_is_changed(t: Trace[log]) =
  t.steps.all(s => s.after.log.take(s.before.log.size) == s.before.log);

@why("whoever changes an entry behind our back is found out by the mark of the last one")
law a_change_shows(all: List[Text], at: 0..=9, did: Text) = {
  let kept = all.fold([], (entries, x) => with_next(entries, who: ana, did: x));
  let changed = kept.take(at) + kept.drop(at).take(1).map(it.with(did: did)) + kept.drop(at + 1);
  return changed == kept or not is_whole(changed, seal: mark_of(kept));
}

test one_that_is_missing_shows = {
  note(ana, did: "took 10 out");
  let seal = note(ana, did: "locked up");
  assert is_whole(log, seal: seal) and not is_whole(log.drop(1), seal: seal);
}
```

Without the line `if mark_of(entries) != seal { return false; }`, `a_change_shows` is false: nothing stands behind the last entry, so only the mark that somebody else keeps can tell. `mark` finds a mistake and a careless hand. Whoever means harm can work out a text with the same mark; against them it has to be a hash made for that, as SHA-256, which a program reaches as `foreign`.

## Leader lease: one at a time

```slg
const LEASE: Time = 10s;

@why("who leads, from when and until when: whoever has not heard more stops by itself at `until`")
type Lease(node: Id[Node], since: Time, until: Time);

state lease: Lease = Lease(Id(0), since: 0s, until: 0s);
state told: Map[Id[Node], Lease];

const a: Id[Node] = Id(1);
const b: Id[Node] = Id(2);

@why("only when the lease of the last one is over, whether that one has gone or only cannot be heard")
@uses(lease.write, told[node].write, clock.read)
@guard(now() >= lease.until else Led)
pub rule stand(node: Id[Node]) = {
  lease = Lease(node, since: now(), until: now() + LEASE);
  told[node] = lease;
}

@why("whoever leads goes on, if it asks in time")
@uses(lease.write, told[node].write, clock.read)
@guard(lease.node == node and lease.since <= now() < lease.until else Over)
pub rule renew(node: Id[Node]) = {
  lease.until = now() + LEASE;
  told[node] = lease;
}

@why("nobody has to wait for a node that says it goes")
@uses(lease.write, told[node].write, clock.read)
@guard(lease.node == node and lease.since <= now() < lease.until else Over)
pub rule resign(node: Id[Node]) = {
  lease.until = now();
  told.remove(node);
}

law it_ends_after_it_began(t: Trace[stand | renew | resign]) =
  t.states.all(w => w.lease.since <= w.lease.until);

@why("what a node was told before is over when the next one begins, so no two lead at once")
law one_at_a_time(t: Trace[stand | renew | resign]) =
  t.states.all(w => w.told.values.all(it == w.lease or it.until <= w.lease.since));

@given(clock.at(0s))
test the_next_one_waits_for_the_end = {
  stand(a);
  stand(b) -> fail Led;
  clock.advance(9s);
  renew(a);
  clock.advance(9s);
  stand(b) -> fail Led;
  clock.advance(1s);
  renew(a) -> fail Over;
  stand(b);
  assert told[b] == lease;
  renew(a) -> fail Over;
  resign(b);
  stand(a);
}
```

Without the line `@guard(now() >= lease.until else Led)`, `one_at_a_time` is false: a second node leads while the first still believes it does. `told` is what each node knows by itself, so the law is about nodes that hear nothing any more. It takes the clocks of all of them to run alike; where they do not, what the leader writes needs a [fence](15-domain-tour.md#distributed-a-lease-with-fencing).

## Limits

All designer-written. What [`green.txt`](../../scripts/programs/green.txt) names passes its own tests and laws on the engine, as it stands here; a law is `sampled`, which finds bugs and proves nothing. One that it does not name may hold a logic error that a test would find at once. Of a line that is said to be missed, the gate tries that one line and no other bug. The page of the B-tree is one leaf: nothing splits, and its `crc` stays 0. The PID gains were picked with a throwaway Python simulation of the plant that is not in this repo; the controller, the motor and the laws are the corpus program [`vocab-control`](../../src/corpus/vocab-control/runs.slg), where the laws are `sampled`.
