// L0 model of spec/sign-in.allium: p6m login, p6m whoami, p6m sso (auth0, aws, azure)
// and the token files under ~/.p6m/auth. Task #68, spec r44; checked against r52 (task #123) and r55 (task #141).
//
// Level 0: each command is one atomic step. stdout is a list of lines; stderr is one
// line split at its ": " separators (Quint has no string concatenation), so
// ["ERROR", "--org is a required for --output k8s-auth"] is "ERROR: --org is a ...".
// Exception: sso azure's stderr is log lines, one element per line (INFO or WARN). Auth0, the
// platform's apps API, AWS, the az CLI and the terminal are outside the system: each
// command draws their outcomes as nondeterministic inputs (ExtIn) and the model never
// looks inside them.
//
// Assumptions:
//   ASSUME-1: a token folder is a scope {org, app}; "" means none. {"", ""} is ~/.p6m/auth
//             itself, {o, ""} the folder for organization o, {o, a} (or {"", a}) the
//             folder for application a below it. A folder's tokens are "absent", "fresh"
//             or "stale" (needing a refresh). The four files (ACCESS_TOKEN, ID_TOKEN,
//             REFRESH_TOKEN, CLIENT_ID) are written together, so one state covers them.
//   ASSUME-2: time passes only through `expire`, which makes any fresh folder stale.
//   ASSUME-3: "refreshes the saved tokens, or signs in if it can't" (Whoami) is read as
//             today's code does it: refresh when stale; if that fails, a device-code sign-in
//             that keeps the folder; if that fails too, a fresh sign-in that clears the
//             folder first. So whoami without a terminal and with tokens it can't refresh
//             leaves that folder empty. sso auth0 does the first two only ("as whoami does"
//             up to its fallback), keeping the folder when both fail.
//   ASSUME-4: "clears the saved tokens" (Login) clears the folder being signed in to and
//             every folder below it: plain login clears everything; login --org clears only
//             that organization's folder. The spec doesn't say which; see the finding on #68.
//   ASSUME-5: --org needs saved tokens at the top folder, and the organization must be one
//             the top token's claims name; both are checked before any token changes. The
//             claims a sign-in or refresh of the top folder yields are drawn as an input
//             (ExtIn.orgs). An organization given by id is not modelled (ORG_FLAGS holds
//             names only); the spec says only that it is refused.
//   ASSUME-6: a token Auth0 issues always carries the claims asked for (assert_claims is not
//             modelled as a separate outcome; a refusal is ExtIn.device = "refused").
//   ASSUME-7: kubeconfig entries are names mapped to the step that last wrote them. auth0
//             adds "<app>.p6m"; aws adds EKS and vcluster names; azure adds AKS names.
//             Whether auth0 keeps or replaces an entry of the same name is the parameter
//             AUTH0_KEEPS_SAME_NAME. kube-rs 0.83's Kubeconfig::merge keeps the first config's
//             names, and p6m passes the new config first, so the new entry wins: `decided`
//             uses false (SsoAuth0: replaced).
//   ASSUME-8: ~/.aws/config is one of "user" (the developer's own, untouched), "p6m-empty"
//             (sso-session p6m and no profiles) or "p6m-profiles". The role pick inside a
//             profile (aws_role_order) is a pure function of AWS's answer and isn't modelled.
//   ASSUME-9: a command that reports an error exits context/config.error_exit_status,
//             which ERROR_EXIT holds (1 since work order 25; it was 0, and every exit was 0,
//             through the import). Every other command exits 0. Usage errors (exit 2) aren't
//             modelled. ExitStatus checks it for every command.
//
// Left out: the exact text of WhoamiText.render (a contract; the model prints
// "whoami:<output>"), the per-app warnings when one kubeconfig merge fails, and the
// role order inside an AWS profile. Whoami's example "no access token saved" (spec r52,
// work order 34) has no run: its error text is part of WhoamiText.render, and a folder
// holding some token files but not its access token can't occur under ASSUME-1.

module sign_in {
  const ORGS: Set[str]          // organizations Auth0 can name in claims
  const ORG_FLAGS: Set[str]     // values --org may take ("" = not given)
  const APPS: Set[str]          // application client ids (--auth, platform apps)
  const EKS: Set[str]           // kubeconfig names sso aws can add
  const AKS_LIST: List[str]     // kubeconfig names sso azure can add, in az's order
  const AKS_INFO: str -> str    // the INFO line sso azure logs to stderr when it adds one
  const AZ_ACCOUNT_INFO: str    // the INFO line it logs for the (one modelled) account
  const KUBE_NAME: str -> str  // application -> its kubeconfig entry name, "<application>.p6m"
  const AUTH0_KEEPS_SAME_NAME: bool
  const ERROR_EXIT: int

  type Scope = { org: str, app: str }
  type Out = { cmd: str, org: str, app: str, ok: bool, stdout: List[str], stderr: List[str], exit: int }

  // What the outside world does during one command (ASSUME: drawn per command).
  type ExtIn = {
    terminal: bool,          // stdin is a terminal
    refreshOk: bool,         // Auth0 accepts the refresh token
    device1: str,            // first device-code sign-in: "ok" | "refused" | "error"
    device2: str,            // second one (whoami's fallback)
    orgs: Set[str],          // organizations named by a newly issued top-level token
    appsApi: bool,           // the platform's apps API answers
    kubeApps: Set[str],      // apps it lists with Kubernetes sign-in
    appRefreshOk: bool,      // application token refresh
    appDevice1: str,
    appDevice2: str,
    awsVars: Set[str],       // which of AWS_VARS are set
    awsToken: str,           // "valid" | "missing" | "expired"
    eks: Set[str],
    az: str,                 // "missing" | "none" | "accounts"
    aks: Set[str],
    kuberlr: bool,           // KUBERLR_RESOLVING_VERSION is set
  }

  val TOP: Scope = { org: "", app: "" }
  pure def scope(o: str, a: str): Scope = { org: o, app: a }
  val SCOPES: Set[Scope] =
    tuples(ORGS.union(Set("")), APPS.union(Set(""))).map(p => { org: p._1, app: p._2 })
  // sso aws checks these in this order and names the first one set (src/sso/aws.rs).
  val AWS_VARS: List[str] = ["AWS_PROFILE", "AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "AWS_SESSION_TOKEN"]
  pure def firstAwsVar(vars: Set[str]): str =
    AWS_VARS.foldl("", (found, v) => if (found == "" and vars.contains(v)) v else found)
  pure def awsUnsetLines(v: str): List[str] =
    if (v == "AWS_PROFILE") ["AWS_PROFILE must be unset for this to work correctly.", "unset AWS_PROFILE"]
    else if (v == "AWS_ACCESS_KEY_ID") ["AWS_ACCESS_KEY_ID must be unset for this to work correctly.", "unset AWS_ACCESS_KEY_ID"]
    else if (v == "AWS_SECRET_ACCESS_KEY") ["AWS_SECRET_ACCESS_KEY must be unset for this to work correctly.", "unset AWS_SECRET_ACCESS_KEY"]
    else ["AWS_SESSION_TOKEN must be unset for this to work correctly.", "unset AWS_SESSION_TOKEN"]

  val AKS: Set[str] = AKS_LIST.foldl(Set(), (acc, n) => acc.union(Set(n)))

  val OUTPUTS: Set[str] = Set("default", "json", "k8s_auth", "access_token", "id_token")

  var tokens: Scope -> str
  var rootOrgs: Set[str]         // organizations the top folder's id token names
  var kube: str -> int           // kubeconfig entry name -> step that last wrote it
  var kubeBefore: str -> int     // kube before the last command
  var kubeDir: bool              // ~/.kube exists
  var awsConfig: str
  var awsBefore: str
  var tokensBefore: Scope -> str
  var deviceCode: bool           // the last command started a device-code sign-in
  var appsCalled: bool           // the last command called the apps API
  var out: Out
  var lastExt: ExtIn             // what the outside world did during the last command
  var lastOutput: str            // whoami's --output in the last command ("" otherwise)
  var lastRefresh: bool          // the last command was login --refresh
  var rootOrgsBefore: Set[str]
  var clock: int

  // ---------------------------------------------------------------------------
  // Token folders

  pure def under(s: Scope, parent: Scope): bool =
    if (parent == { org: "", app: "" }) true
    else if (parent.app == "") s.org == parent.org
    else s == parent

  pure def clearScope(t: Scope -> str, s: Scope): Scope -> str =
    t.keys().mapBy(k => if (under(k, s)) "absent" else t.get(k))

  type Step = { t: Scope -> str, ok: bool, err: str, device: bool }

  // try_refresh: refresh when stale (or forced); unforced, fall back to a device-code
  // sign-in that keeps the folder (ASSUME-3).
  pure def tryRefresh(t: Scope -> str, s: Scope, force: bool, refreshOk: bool,
                      terminal: bool, device: str): Step =
    val st = t.get(s)
    if (force)
      if (st != "absent" and refreshOk) { t: t.set(s, "fresh"), ok: true, err: "", device: false }
      else { t: t, ok: false, err: "unable to refresh tokens", device: false }
    else if (st == "fresh") { t: t, ok: true, err: "", device: false }
    else if (st != "absent" and refreshOk) { t: t.set(s, "fresh"), ok: true, err: "", device: false }
    else if (not(terminal)) { t: t, ok: false, err: "NO_TERMINAL", device: false }
    else if (device == "ok") { t: t.set(s, "fresh"), ok: true, err: "", device: true }
    else { t: t, ok: false, err: "unable to login", device: true }

  // try_login with force: clear the folder and everything below it, then sign in.
  pure def tryLogin(t: Scope -> str, s: Scope, terminal: bool, device: str): Step =
    val t1 = clearScope(t, s)
    if (not(terminal)) { t: t1, ok: false, err: "NO_TERMINAL", device: false }
    else if (device == "ok") { t: t1.set(s, "fresh"), ok: true, err: "", device: true }
    else { t: t1, ok: false, err: "unable to login", device: true }

  // whoami's "refresh, or sign in if it can't" (ASSUME-3).
  pure def refreshOrSignIn(t: Scope -> str, s: Scope, refreshOk: bool, terminal: bool,
                           d1: str, d2: str): Step =
    val r1 = tryRefresh(t, s, false, refreshOk, terminal, d1)
    if (r1.ok) r1
    else
      val r2 = tryLogin(r1.t, s, terminal, d2)
      { ...r2, device: r1.device or r2.device }

  pure def errText(cmd: str, err: str): str =
    if (err != "NO_TERMINAL") err
    else if (cmd == "login") "Please run `<p6m> login` in an interactive session."
    else if (cmd == "whoami") "Please run `<p6m> whoami` in an interactive session."
    else if (cmd == "sso auth0") "Please run `<p6m> sso auth0` in an interactive session."
    else "Please run `<p6m> sso` in an interactive session."

  // sso auth0's errors carry "Unable to SSO using Auth0" first; plain sso's don't.
  pure def ssoPrefix(cmd: str): List[str] =
    if (cmd == "sso auth0") ["ERROR", "Unable to SSO using Auth0"] else ["ERROR"]

  val AZ_WARN: str =
    "WARN: No Azure accounts found, make sure that you have run \n\n\taz login\nand have access to at least one Azure account."

  pure def whoamiLine(output: str): str =
    if (output == "default") "whoami:default"
    else if (output == "json") "whoami:json"
    else if (output == "k8s_auth") "whoami:k8s_auth"
    else if (output == "access_token") "whoami:access_token"
    else "whoami:id_token"

  pure def orgCheck(t: Scope -> str, orgs: Set[str], org: str): str =
    if (org == "") ""
    else if (t.get(TOP) == "absent") "Please run `p6m login` before acquiring an organization token."
    else if (not(orgs.contains(org))) "missing desired organization in access token claims"
    else ""

  // A newly issued or refreshed top-level token names its organizations afresh.
  pure def newOrgs(before: Scope -> str, after: Scope -> str, s: Scope, old: Set[str], ext: ExtIn): Set[str] =
    if (s == TOP and after.get(TOP) == "fresh" and before.get(TOP) != "fresh") ext.orgs
    else if (after.get(TOP) == "absent") Set()
    else old

  pure def writeKube(k: str -> int, names: Set[str], at: int, keep: bool): str -> int =
    names.fold(k, (acc, n) => if (keep and acc.keys().contains(n)) acc else acc.put(n, at))

  action finish(cmd: str, org: str, app: str, ok: bool, so: List[str], se: List[str],
                t: Scope -> str, orgs: Set[str], k: str -> int, dir: bool, aws: str,
                dev: bool, apps: bool): bool = all {
    tokensBefore' = tokens, kubeBefore' = kube, awsBefore' = awsConfig, rootOrgsBefore' = rootOrgs,
    tokens' = t, rootOrgs' = orgs, kube' = k, kubeDir' = dir, awsConfig' = aws,
    deviceCode' = dev, appsCalled' = apps,
    out' = { cmd: cmd, org: org, app: app, ok: ok, stdout: so, stderr: se, exit: if (ok) 0 else ERROR_EXIT },
    clock' = clock + 1,
  }

  // ---------------------------------------------------------------------------
  // Commands (SignInCommands)

  // p6m login [--org ORG] [-r|--refresh]
  action login(org: str, refresh: bool, ext: ExtIn): bool = all {
    lastExt' = ext, lastOutput' = "", lastRefresh' = refresh,
    loginBody(org, refresh, ext),
  }

  action loginBody(org: str, refresh: bool, ext: ExtIn): bool =
    val s = scope(org, "")
    val pre = orgCheck(tokens, rootOrgs, org)
    if (pre != "")
      finish("login", org, "", false, [], ["ERROR", pre],
             tokens, rootOrgs, kube, kubeDir, awsConfig, false, false)
    else
      val r = if (refresh) tryRefresh(tokens, s, true, ext.refreshOk, ext.terminal, ext.device1)
              else tryLogin(tokens, s, ext.terminal, ext.device1)
      val orgs = newOrgs(tokens, r.t, s, rootOrgs, ext)
      if (r.ok)
        finish("login", org, "", true, ["Logged in!", "whoami:default"], [],
               r.t, orgs, kube, kubeDir, awsConfig, r.device, false)
      else
        finish("login", org, "", false, [], ["ERROR: Please re-run `p6m login`", errText("login", r.err)],
               r.t, orgs, kube, kubeDir, awsConfig, r.device, false)

  // p6m whoami [--output O] [--org ORG] [--auth CLIENT_ID]
  action whoami(output: str, org: str, app: str, ext: ExtIn): bool = all {
    lastExt' = ext, lastOutput' = output, lastRefresh' = false,
    whoamiBody(output, org, app, ext),
  }

  action whoamiBody(output: str, org: str, app: str, ext: ExtIn): bool =
    val s = scope(org, "")
    val pre = orgCheck(tokens, rootOrgs, org)
    if (pre != "")
      finish("whoami", org, app, false, [], ["ERROR", "Unknown organizatization", pre],
             tokens, rootOrgs, kube, kubeDir, awsConfig, false, false)
    else
      val r = refreshOrSignIn(tokens, s, ext.refreshOk, ext.terminal, ext.device1, ext.device2)
      val orgs = newOrgs(tokens, r.t, s, rootOrgs, ext)
      if (not(r.ok))
        finish("whoami", org, app, false, [], ["ERROR", errText("whoami", r.err)],
               r.t, orgs, kube, kubeDir, awsConfig, r.device, false)
      else
        // WhoamiApplication: --auth with k8s-auth signs in to the app unless kuberlr.
        val wantsApp = output == "k8s_auth" and app != "" and not(ext.kuberlr)
        val a = scope(org, app)
        val ra =
          if (not(wantsApp)) { t: r.t, ok: true, err: "", device: false }
          else if (not(ext.appsApi)) { t: r.t, ok: false, err: "Unable to get app", device: false }
          else refreshOrSignIn(r.t, a, ext.appRefreshOk, ext.terminal, ext.appDevice1, ext.appDevice2)
        val dev = r.device or ra.device
        if (not(ra.ok))
          finish("whoami", org, app, false, [], ["ERROR", "Unable to authenticate", errText("whoami", ra.err)],
                 ra.t, orgs, kube, kubeDir, awsConfig, dev, wantsApp)
        else if (output == "k8s_auth" and org == "")
          finish("whoami", org, app, false, [], ["ERROR", "--org is a required for --output k8s-auth"],
                 ra.t, orgs, kube, kubeDir, awsConfig, dev, wantsApp)
        else
          finish("whoami", org, app, true, [whoamiLine(output)], [],
                 ra.t, orgs, kube, kubeDir, awsConfig, dev, wantsApp)

  // p6m sso [auth0]  (plain sso runs auth0 only; sso never takes an organization)
  action ssoAuth0(cmd: str, ext: ExtIn): bool = all {
    lastExt' = ext, lastOutput' = "", lastRefresh' = false,
    ssoAuth0Body(cmd, ext),
  }

  action ssoAuth0Body(cmd: str, ext: ExtIn): bool =
    val r = tryRefresh(tokens, TOP, false, ext.refreshOk, ext.terminal, ext.device1)
    val orgs = newOrgs(tokens, r.t, TOP, rootOrgs, ext)
    if (not(r.ok))
      finish(cmd, "", "", false, [], ssoPrefix(cmd).concat(["Please re-run `p6m login`", errText(cmd, r.err)]),
             r.t, orgs, kube, true, awsConfig, r.device, false)
    else if (not(ext.appsApi))
      finish(cmd, "", "", false, [], ssoPrefix(cmd).concat(["Unable to fetch apps"]),
             r.t, orgs, kube, true, awsConfig, r.device, true)
    else
      val names = ext.kubeApps.map(a => KUBE_NAME.get(a))
      finish(cmd, "", "", true, [], [],
             r.t, orgs, writeKube(kube, names, clock, AUTH0_KEEPS_SAME_NAME), true, awsConfig, r.device, true)

  // p6m sso aws
  action ssoAws(ext: ExtIn): bool = all {
    lastExt' = ext, lastOutput' = "", lastRefresh' = false,
    ssoAwsBody(ext),
  }

  action ssoAwsBody(ext: ExtIn): bool =
    if (ext.awsVars != Set())
      finish("sso aws", "", "", false, [], ["ERROR"].concat(awsUnsetLines(firstAwsVar(ext.awsVars))),
             tokens, rootOrgs, kube, true, awsConfig, false, false)
    else if (ext.awsToken != "valid")
      finish("sso aws", "", "", false, [], ["ERROR: try logging in? aws sso login --sso-session p6m"],
             tokens, rootOrgs, kube, true, "p6m-empty", false, false)
    else
      finish("sso aws", "", "", true, [], [],
             tokens, rootOrgs, writeKube(kube, ext.eks, clock, false), true, "p6m-profiles", false, false)

  // p6m sso azure
  action ssoAzure(ext: ExtIn): bool = all {
    lastExt' = ext, lastOutput' = "", lastRefresh' = false,
    ssoAzureBody(ext),
  }

  action ssoAzureBody(ext: ExtIn): bool =
    if (ext.az != "accounts")
      finish("sso azure", "", "", true, [], [AZ_WARN],
             tokens, rootOrgs, kube, true, awsConfig, false, false)
    else
      finish("sso azure", "", "", true, [], [AZ_ACCOUNT_INFO].concat(AKS_LIST.select(n => ext.aks.contains(n)).foldl([], (acc, n) => acc.append(AKS_INFO.get(n)))),
             tokens, rootOrgs, writeKube(kube, ext.aks, clock, false), true, awsConfig, false, false)

  // Time passes: a fresh folder goes stale (ASSUME-2).
  action expire(s: Scope): bool = all {
    tokens.get(s) == "fresh",
    lastExt' = NO_EXT, lastOutput' = "", lastRefresh' = false,
    finish("expire", s.org, s.app, true, [], [], tokens.set(s, "stale"), rootOrgs, kube, kubeDir, awsConfig, false, false),
  }

  // ---------------------------------------------------------------------------
  // Init and step

  val NO_EXT: ExtIn = {
    terminal: true, refreshOk: true, device1: "ok", device2: "ok", orgs: Set(),
    appsApi: true, kubeApps: Set(), appRefreshOk: true, appDevice1: "ok", appDevice2: "ok",
    awsVars: Set(), awsToken: "valid", eks: Set(), az: "accounts", aks: Set(), kuberlr: false,
  }
  val NO_OUT: Out = { cmd: "init", org: "", app: "", ok: true, stdout: [], stderr: [], exit: 0 }

  action initWith(t: Scope -> str, orgs: Set[str], k: str -> int, aws: str): bool = all {
    tokens' = t, tokensBefore' = t, rootOrgs' = orgs, rootOrgsBefore' = orgs, lastRefresh' = false, kube' = k, kubeBefore' = k,
    kubeDir' = false, awsConfig' = aws, awsBefore' = aws, deviceCode' = false,
    appsCalled' = false, out' = NO_OUT, clock' = 1, lastExt' = NO_EXT, lastOutput' = "",
  }

  val NO_TOKENS: Scope -> str = SCOPES.mapBy(_ => "absent")
  val anyName: Set[str] = APPS.map(a => KUBE_NAME.get(a)).union(EKS).union(AKS)

  action init = {
    nondet existing = anyName.powerset().oneOf()
    nondet aws = Set("user", "p6m-profiles").oneOf()
    initWith(NO_TOKENS, Set(), existing.mapBy(_ => 0), aws)
  }

  val DEVICE: Set[str] = Set("ok", "refused", "error")

  action step = {
    nondet terminal = Bool.oneOf()
    nondet refreshOk = Bool.oneOf()
    nondet d1 = DEVICE.oneOf()
    nondet d2 = DEVICE.oneOf()
    nondet orgs = ORGS.powerset().oneOf()
    nondet appsApi = Bool.oneOf()
    nondet kubeApps = APPS.powerset().oneOf()
    nondet appRefreshOk = Bool.oneOf()
    nondet ad1 = DEVICE.oneOf()
    nondet ad2 = DEVICE.oneOf()
    nondet awsVars = AWS_VARS.foldl(Set(), (acc, v) => acc.union(Set(v))).powerset().oneOf()
    nondet awsToken = Set("valid", "missing", "expired").oneOf()
    nondet eks = EKS.powerset().oneOf()
    nondet az = Set("missing", "none", "accounts").oneOf()
    nondet aks = AKS.powerset().oneOf()
    nondet kuberlr = Bool.oneOf()
    val ext: ExtIn = {
      terminal: terminal, refreshOk: refreshOk, device1: d1, device2: d2, orgs: orgs,
      appsApi: appsApi, kubeApps: kubeApps, appRefreshOk: appRefreshOk, appDevice1: ad1,
      appDevice2: ad2, awsVars: awsVars, awsToken: awsToken, eks: eks, az: az, aks: aks,
      kuberlr: kuberlr,
    }
    nondet org = ORG_FLAGS.oneOf()
    nondet app = APPS.union(Set("")).oneOf()
    nondet output = OUTPUTS.oneOf()
    nondet refresh = Bool.oneOf()
    nondet s = SCOPES.oneOf()
    any {
      login(org, refresh, ext),
      whoami(output, org, app, ext),
      ssoAuth0("sso", ext),
      ssoAuth0("sso auth0", ext),
      ssoAws(ext),
      ssoAzure(ext),
      expire(s),
    }
  }

  // ---------------------------------------------------------------------------
  // Properties, one per modeled clause

  val changedTokens: Set[Scope] = SCOPES.filter(s => tokens.get(s) != tokensBefore.get(s))
  val wroteTokens: Set[Scope] = SCOPES.filter(s => tokens.get(s) == "fresh" and tokensBefore.get(s) != "fresh")

  // TokenFiles: tokens are written only to the folder the command signed in to: the top
  // folder, the named organization's, or the named application's below it. An
  // organization or application folder is written only while the top folder has tokens.
  val TokenFiles: bool =
    (out.cmd != "expire") implies wroteTokens.forall(s =>
      s == scope(out.org, "") or s == scope(out.org, out.app))
    and wroteTokens.forall(s => s != TOP implies tokens.get(TOP) != "absent")

  // Login: a plain login clears the folder first and signs in afresh with a device code;
  // on success it prints "Logged in!" then whoami; on failure the error is prefixed
  // "Please re-run `p6m login`" and the exit status is ERROR_EXIT.
  val Login: bool = out.cmd == "login" implies and {
    out.exit == (if (out.ok) 0 else ERROR_EXIT),
    out.ok implies (out.stdout == ["Logged in!", "whoami:default"] and tokens.get(scope(out.org, "")) == "fresh"),
    // A refusal of --org is printed alone; any other failure leads with "Please re-run".
    not(out.ok) implies (out.stdout == [] and out.stderr.length() >= 1
                         and (out.stderr[0] == "ERROR: Please re-run `p6m login`"
                              or out.stderr == ["ERROR", orgCheck(tokensBefore, rootOrgsBefore, out.org)])),
    (orgCheck(tokensBefore, rootOrgsBefore, out.org) != "") implies
      out.stderr == ["ERROR", orgCheck(tokensBefore, rootOrgsBefore, out.org)],
    // Signing in afresh (plain login, past the --org check): the folder signed in to and
    // every folder below it were cleared, so only that folder can hold tokens afterwards,
    // and no folder outside it changed.
    neededSignIn implies SCOPES.forall(k =>
      if (under(k, scope(out.org, ""))) (k != scope(out.org, "") implies tokens.get(k) == "absent")
      else tokens.get(k) == tokensBefore.get(k)),
    // login -r refreshes one folder and touches no other.
    lastRefresh implies changedTokens.forall(k => k == scope(out.org, "")),
    out.ok iff (out.stdout != []),
  }

  // Whoami: success means the folder asked for holds fresh tokens and the output is
  // printed; an unknown organization changes nothing.
  val Whoami: bool = out.cmd == "whoami" implies and {
    out.exit == (if (out.ok) 0 else ERROR_EXIT),
    out.ok implies (tokens.get(scope(out.org, "")) == "fresh" and out.stdout.length() == 1),
    (orgCheck(tokensBefore, rootOrgsBefore, out.org) != "") implies and {
      out.stderr == ["ERROR", "Unknown organizatization", orgCheck(tokensBefore, rootOrgsBefore, out.org)],
      tokens == tokensBefore, not(deviceCode),
    },
  }

  // WhoamiApplication: the apps API is called only for k8s-auth with --auth (and not under
  // kuberlr); a successful k8s-auth with --auth outside kuberlr leaves the app folder fresh.
  val WhoamiApplication: bool = out.cmd == "whoami" implies and {
    appsCalled implies (out.app != "" and lastOutput == "k8s_auth" and not(lastExt.kuberlr)
                        and tokens.get(scope(out.org, "")) == "fresh"),
    (out.ok and out.app != "" and lastOutput == "k8s_auth" and not(lastExt.kuberlr)) implies appsCalled,
    (out.app == "") implies wroteTokens.forall(s => s.app == ""),
    (out.ok and appsCalled) implies tokens.get(scope(out.org, out.app)) == "fresh",
  }

  // SignInNeedsTerminal: no device-code sign-in ever starts without a terminal; when one is
  // needed, the command reports an error (signInNeedsTerminalTest, loginNoTerminalTest) and
  // that error exits ERROR_EXIT.
  // A folder needs a sign-in when it has no tokens, or stale ones the refresh fails for.
  pure def needsSignIn(before: Scope -> str, s: Scope, refreshOk: bool): bool =
    before.get(s) == "absent" or (before.get(s) == "stale" and not(refreshOk))

  // The command needed a sign-in, computed from the state before it and its inputs, not
  // from how the command went: plain login always signs in; login -r never does; whoami
  // and sso auth0 do when their folder needs one (whoami only once --org passed its check);
  // whoami --auth also when the application's folder needs one.
  val neededSignIn: bool =
    if (out.cmd == "login") not(lastRefresh) and orgCheck(tokensBefore, rootOrgsBefore, out.org) == ""
    else if (out.cmd == "sso" or out.cmd == "sso auth0") needsSignIn(tokensBefore, TOP, lastExt.refreshOk)
    else if (out.cmd == "whoami")
      orgCheck(tokensBefore, rootOrgsBefore, out.org) == "" and (
        needsSignIn(tokensBefore, scope(out.org, ""), lastExt.refreshOk)
        or (lastOutput == "k8s_auth" and out.app != "" and not(lastExt.kuberlr) and lastExt.appsApi
            and needsSignIn(tokensBefore, scope(out.org, out.app), lastExt.appRefreshOk)))
    else false

  pure def cmdWord(cmd: str): str =
    if (cmd == "login") "login" else if (cmd == "whoami") "whoami" else if (cmd == "sso auth0") "sso auth0" else "sso"

  val SignInNeedsTerminal: bool = and {
    deviceCode implies lastExt.terminal,
    // ErrorReported: a needed sign-in without a terminal fails, saying to rerun interactively.
    (neededSignIn and not(lastExt.terminal)) implies
      (not(out.ok) and out.exit == ERROR_EXIT and out.stdout == [] and out.stderr.length() > 0
       and out.stderr[out.stderr.length() - 1] == errText(cmdWord(out.cmd), "NO_TERMINAL")),
  }

  // SsoAuth0: ~/.kube exists, ~/.aws/config untouched, entries of the same name replaced
  // (under AUTH0_KEEPS_SAME_NAME), and only "<app>.p6m" names are added.
  val SsoAuth0: bool = (out.cmd == "sso" or out.cmd == "sso auth0") implies and {
    not(out.ok) implies (out.stderr.length() > 0 and out.stderr[0] == "ERROR"
                         and ((out.stderr[1] == "Unable to SSO using Auth0") iff (out.cmd == "sso auth0"))),
    kubeDir,
    awsConfig == awsBefore,
    AUTH0_KEEPS_SAME_NAME implies kubeBefore.keys().forall(n => kube.keys().contains(n) and kube.get(n) == kubeBefore.get(n)),
    kube.keys().forall(n => kubeBefore.keys().contains(n) or APPS.exists(a => n == KUBE_NAME.get(a))),
  }

  // SsoAwsRefuses: with an AWS variable set, nothing is written.
  val SsoAwsRefuses: bool =
    (out.cmd == "sso aws" and lastExt.awsVars != Set()) implies and {
      not(out.ok), out.exit == ERROR_EXIT,
      // names a variable that is set, the first in AWS_VARS order, and says to unset it
      out.stderr == ["ERROR"].concat(awsUnsetLines(firstAwsVar(lastExt.awsVars))),
      lastExt.awsVars.contains(firstAwsVar(lastExt.awsVars)),
      awsConfig == awsBefore, kube == kubeBefore,
    }

  // SsoAws: once past the variable check, ~/.aws/config is p6m's (empty if there is no SSO
  // token, profiles if there is), and kube entries are added only with a valid token.
  val SsoAws: bool =
    (out.cmd == "sso aws" and lastExt.awsVars == Set())
      implies and {
        out.ok iff lastExt.awsToken == "valid",
        kubeDir,
        out.ok implies awsConfig == "p6m-profiles",
        not(out.ok) implies (awsConfig == "p6m-empty" and kube == kubeBefore),
        kube.keys().forall(n => kubeBefore.keys().contains(n) or EKS.contains(n)),
      }

  // SsoAzure: never an error exit; without az or accounts, a warning and no change.
  val SsoAzure: bool = out.cmd == "sso azure" implies and {
    out.ok, out.exit == 0, kubeDir, awsConfig == awsBefore,
    kube.keys().forall(n => kubeBefore.keys().contains(n) or AKS.contains(n)),
    (lastExt.az != "accounts") iff (out.stderr == [AZ_WARN]),
    // with accounts, stderr holds only INFO lines: the account, then each cluster added
    (lastExt.az == "accounts") implies out.stderr.length() == 1 + lastExt.aks.size(),
    (lastExt.az != "accounts") implies kube == kubeBefore,
  }

  // SignInCommands: the commands are exactly these; sso commands never touch tokens' orgs.
  val SignInCommands: bool =
    Set("init", "login", "whoami", "sso", "sso auth0", "sso aws", "sso azure", "expire").contains(out.cmd)
    and (Set("sso", "sso auth0", "sso aws", "sso azure").contains(out.cmd) implies (out.org == "" and changedTokens.forall(s => s == TOP)))

  // Supporting property (not a clause): only the commands that sign in to the platform
  // ever start a device-code sign-in.
  val DeviceCodeOnlyWhenSigningIn: bool =
    deviceCode implies Set("login", "whoami", "sso", "sso auth0").contains(out.cmd)

  // ExitStatus (ASSUME-9, ErrorReporting in context.allium): a command that reports an
  // error exits ERROR_EXIT, and every other command exits 0.
  val ExitStatus: bool = out.exit == (if (out.ok) 0 else ERROR_EXIT)

  val allInvariants: bool = and {
    ExitStatus, TokenFiles, Login, Whoami, WhoamiApplication, SignInNeedsTerminal,
    SsoAuth0, SsoAwsRefuses, SsoAws, SsoAzure, SignInCommands, DeviceCodeOnlyWhenSigningIn,
  }
}

module decided {
  import sign_in(
    ORGS = Set("acme", "globex"),
    ORG_FLAGS = Set("", "acme", "globex"),
    APPS = Set("app123"),
    KUBE_NAME = Map("app123" -> "acme-dev.p6m"),
    EKS = Set("eks-a"),
    AKS_LIST = ["aks-a"],
    AKS_INFO = Map("aks-a" -> "INFO: aks: update-kubectx: aks-a"),
    AZ_ACCOUNT_INFO = "INFO: list-clusters: One",
    AUTH0_KEEPS_SAME_NAME = false,
    ERROR_EXIT = 1,
  ).*

  val NOKUBE: str -> int = Map()
  pure def ext(overrides: ExtIn): ExtIn = overrides

  // TokenFiles / example: tokens on disk
  run tokensOnDiskTest =
    initWith(NO_TOKENS, Set(), NOKUBE, "user")
      .then(login("", false, { ...NO_EXT, orgs: Set("acme") }))
      .then(all { assert(tokens.get(TOP) == "fresh"), login("acme", false, NO_EXT) })
      .then(all { assert(tokens.get(scope("acme", "")) == "fresh"),
                  whoami("k8s_auth", "acme", "app123", NO_EXT) })
      .then(all { assert(tokens.get(scope("acme", "app123")) == "fresh"), assert(allInvariants),
                  expire(TOP) })

  // Login / example: login
  run loginTest =
    initWith(SCOPES.mapBy(_ => "stale"), Set("acme"), NOKUBE, "user")
      .then(login("", false, NO_EXT))
      .then(all {
        assert(out.stdout == ["Logged in!", "whoami:default"]),
        assert(deviceCode),
        // cleared first: every folder below the top one is gone
        assert(SCOPES.forall(s => s != TOP implies tokens.get(s) == "absent")),
        assert(tokens.get(TOP) == "fresh"),
        assert(allInvariants),
        expire(TOP),
      })

  // Login / example: no terminal
  run loginNoTerminalTest =
    initWith(SCOPES.mapBy(_ => "fresh"), Set("acme"), NOKUBE, "user")
      .then(login("", false, { ...NO_EXT, terminal: false }))
      .then(all {
        assert(tokens == NO_TOKENS),
        assert(out.stderr == ["ERROR: Please re-run `p6m login`", "Please run `<p6m> login` in an interactive session."]),
        assert(out.exit == 1),
        assert(not(deviceCode)),
        assert(allInvariants),
        ssoAzure(NO_EXT),
      })

  // Login with --refresh refreshes and keeps the other folders.
  run loginRefreshTest =
    initWith(SCOPES.mapBy(_ => "stale"), Set("acme"), NOKUBE, "user")
      .then(login("", true, NO_EXT))
      .then(all {
        assert(tokens == SCOPES.mapBy(s => if (s == TOP) "fresh" else "stale")),
        assert(not(deviceCode)),
        assert(allInvariants),
        expire(TOP),
      })

  // Whoami / example: who am I
  run whoamiTest =
    initWith(NO_TOKENS.set(TOP, "fresh"), Set("acme"), NOKUBE, "user")
      .then(whoami("default", "", "", NO_EXT))
      .then(all { assert(out.stdout == ["whoami:default"]), assert(tokens == tokensBefore),
                  assert(allInvariants), expire(TOP) })

  // Whoami / example: a Kubernetes credential
  run whoamiK8sTest =
    initWith(NO_TOKENS.set(TOP, "fresh"), Set("acme"), NOKUBE, "user")
      .then(whoami("k8s_auth", "acme", "", NO_EXT))
      .then(all { assert(out.ok), assert(out.stdout == ["whoami:k8s_auth"]),
                  assert(tokens.get(scope("acme", "")) == "fresh"), assert(allInvariants), expire(TOP) })

  // Whoami / example: k8s-auth without --org
  run whoamiK8sNoOrgTest =
    initWith(NO_TOKENS.set(TOP, "fresh"), Set("acme"), NOKUBE, "user")
      .then(whoami("k8s_auth", "", "", NO_EXT))
      .then(all { assert(out.stderr == ["ERROR", "--org is a required for --output k8s-auth"]),
                  assert(not(out.ok)), assert(allInvariants), expire(TOP) })

  // Whoami / example: an organization the token doesn't name
  run whoamiUnknownOrgTest =
    initWith(NO_TOKENS.set(TOP, "fresh"), Set("acme"), NOKUBE, "user")
      .then(whoami("default", "globex", "", NO_EXT))
      .then(all {
        assert(out.stderr == ["ERROR", "Unknown organizatization", "missing desired organization in access token claims"]),
        assert(tokens == tokensBefore), assert(allInvariants), expire(TOP) })

  // Whoami falls back to signing in when refresh fails, clearing the folder (ASSUME-3).
  run whoamiFallbackTest =
    initWith(NO_TOKENS.set(TOP, "stale"), Set("acme"), NOKUBE, "user")
      .then(whoami("default", "", "", { ...NO_EXT, refreshOk: false, device1: "refused" }))
      .then(all { assert(out.ok), assert(deviceCode), assert(tokens.get(TOP) == "fresh"),
                  assert(allInvariants), expire(TOP) })

  // WhoamiApplication / example: kuberlr
  run kuberlrTest =
    initWith(NO_TOKENS.set(TOP, "fresh").set(scope("acme", ""), "fresh"), Set("acme"), NOKUBE, "user")
      .then(whoami("k8s_auth", "acme", "app123", { ...NO_EXT, kuberlr: true }))
      .then(all { assert(out.ok), assert(not(appsCalled)),
                  assert(tokens.get(scope("acme", "app123")) == "absent"),
                  assert(out.stdout == ["whoami:k8s_auth"]), assert(allInvariants), expire(TOP) })

  // WhoamiApplication: without kuberlr the application is signed in to.
  run whoamiAppTest =
    initWith(NO_TOKENS.set(TOP, "fresh").set(scope("acme", ""), "fresh"), Set("acme"), NOKUBE, "user")
      .then(whoami("k8s_auth", "acme", "app123", NO_EXT))
      .then(all { assert(out.ok), assert(appsCalled),
                  assert(tokens.get(scope("acme", "app123")) == "fresh"), assert(allInvariants), expire(TOP) })

  // SignInNeedsTerminal / example: signing in needs a terminal
  run signInNeedsTerminalTest =
    initWith(NO_TOKENS.set(TOP, "stale"), Set("acme"), NOKUBE, "user")
      .then(whoami("default", "", "", { ...NO_EXT, terminal: false, refreshOk: false }))
      .then(all {
        assert(out.stderr == ["ERROR", "Please run `<p6m> whoami` in an interactive session."]),
        assert(out.exit == 1), assert(not(deviceCode)), assert(not(out.ok)),
        assert(tokens.get(TOP) == "absent"),   // ASSUME-3: the fallback cleared it
        assert(allInvariants), ssoAzure(NO_EXT) })

  // SignInNeedsTerminal: p6m sso with tokens it can't refresh and no terminal fails, and
  // keeps the folder (sso auth0 has no clearing fallback, ASSUME-3).
  run ssoNoTerminalTest =
    initWith(NO_TOKENS.set(TOP, "stale"), Set("acme"), NOKUBE, "user")
      .then(ssoAuth0("sso", { ...NO_EXT, terminal: false, refreshOk: false, kubeApps: Set("app123") }))
      .then(all {
        assert(not(out.ok)), assert(not(deviceCode)), assert(not(appsCalled)),
        assert(out.stderr == ["ERROR", "Please re-run `p6m login`",
                              "Please run `<p6m> sso` in an interactive session."]),
        assert(tokens.get(TOP) == "stale"), assert(kube == NOKUBE), assert(kubeDir),
        assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // sso auth0 names itself, and leads with "Unable to SSO using Auth0".
  run ssoAuth0NoTerminalTest =
    initWith(NO_TOKENS, Set(), NOKUBE, "user")
      .then(ssoAuth0("sso auth0", { ...NO_EXT, terminal: false }))
      .then(all {
        assert(out.stderr == ["ERROR", "Unable to SSO using Auth0", "Please re-run `p6m login`",
                              "Please run `<p6m> sso auth0` in an interactive session."]),
        assert(tokens == NO_TOKENS), assert(kubeDir), assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // SsoAwsRefuses: only AWS_ACCESS_KEY_ID set; the error names it.
  run ssoAwsRefusesKeyTest =
    initWith(NO_TOKENS, Set(), NOKUBE, "user")
      .then(ssoAws({ ...NO_EXT, awsVars: Set("AWS_ACCESS_KEY_ID", "AWS_SESSION_TOKEN") }))
      .then(all {
        assert(out.stderr == ["ERROR", "AWS_ACCESS_KEY_ID must be unset for this to work correctly.", "unset AWS_ACCESS_KEY_ID"]),
        assert(awsConfig == "user"), assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // SsoAuth0 / example: sso alone
  run ssoAloneTest =
    initWith(NO_TOKENS.set(TOP, "fresh"), Set("acme"), NOKUBE, "user")
      .then(ssoAuth0("sso", { ...NO_EXT, kubeApps: Set("app123") }))
      .then(all { assert(out.ok), assert(kubeDir), assert(awsConfig == "user"),
                  assert(kube.keys() == Set("acme-dev.p6m")), assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // SsoAuth0 / example: auth0 clusters (an existing entry of the same name is replaced)
  run ssoAuth0ReplacesTest =
    initWith(NO_TOKENS.set(TOP, "fresh"), Set("acme"), Map("acme-dev.p6m" -> 0), "user")
      .then(ssoAuth0("sso auth0", { ...NO_EXT, kubeApps: Set("app123") }))
      .then(all { assert(out.ok), assert(kube.keys() == Set("acme-dev.p6m")),
                  assert(kube.get("acme-dev.p6m") != 0), assert(allInvariants),
                  ssoAzure({ ...NO_EXT, az: "none" }) })

  // SsoAwsRefuses / example: AWS variables set
  run ssoAwsRefusesTest =
    initWith(NO_TOKENS, Set(), NOKUBE, "user")
      .then(ssoAws({ ...NO_EXT, awsVars: Set("AWS_PROFILE"), eks: Set("eks-a") }))
      .then(all { assert(not(out.ok)), assert(awsConfig == "user"), assert(kube == NOKUBE),
                  assert(out.exit == 1), assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // SsoAws / example: AWS, and example: clusters (same-name entries replaced)
  run ssoAwsTest =
    initWith(NO_TOKENS, Set(), Map("eks-a" -> 0), "user")
      .then(ssoAws({ ...NO_EXT, eks: Set("eks-a") }))
      .then(all { assert(out.ok), assert(awsConfig == "p6m-profiles"), assert(kube.get("eks-a") != 0),
                  assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // SsoAws / example: no SSO token (config written, then the error)
  run ssoAwsNoTokenTest =
    initWith(NO_TOKENS, Set(), NOKUBE, "user")
      .then(ssoAws({ ...NO_EXT, awsToken: "expired", eks: Set("eks-a") }))
      .then(all { assert(not(out.ok)), assert(awsConfig == "p6m-empty"), assert(kube == NOKUBE),
                  assert(out.stderr == ["ERROR: try logging in? aws sso login --sso-session p6m"]),
                  assert(out.exit == 1),
                  assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // SsoAzure / example: Azure
  run ssoAzureTest =
    initWith(NO_TOKENS, Set(), NOKUBE, "user")
      .then(ssoAzure({ ...NO_EXT, aks: Set("aks-a") }))
      .then(all { assert(kube.keys() == Set("aks-a")),
                  assert(out.stderr == ["INFO: list-clusters: One", "INFO: aks: update-kubectx: aks-a"]),
                  assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // SsoAzure / example: no az, or no accounts
  run ssoAzureNoAzTest =
    initWith(NO_TOKENS, Set(), NOKUBE, "user")
      .then(ssoAzure({ ...NO_EXT, az: "missing", aks: Set("aks-a") }))
      .then(all { assert(out.ok), assert(out.exit == 0), assert(kube == NOKUBE),
                  assert(out.stderr == ["WARN: No Azure accounts found, make sure that you have run \n\n\taz login\nand have access to at least one Azure account."]), assert(allInvariants), ssoAzure({ ...NO_EXT, az: "none" }) })

  // A refused path: login --org before any sign-in is refused (ASSUME-5) and writes no
  // token, so nothing is left to expire.
  run loginOrgFirstRefusedTest =
    initWith(NO_TOKENS, Set(), NOKUBE, "user")
      .then(login("acme", false, NO_EXT))
      .then(all {
        assert(not(out.ok)),
        assert(out.stderr == ["ERROR", "Please run `p6m login` before acquiring an organization token."]),
        assert(tokens == NO_TOKENS), assert(not(deviceCode)), assert(allInvariants),
        expire(TOP),
      })
      .fail()
}
