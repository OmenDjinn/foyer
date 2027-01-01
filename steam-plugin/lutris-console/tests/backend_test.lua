-- Tests of backend/main.lua with stub Millennium modules. Run: luajit tests/backend_test.lua (from the plugin dir)
-- Everything it writes goes into a fresh temporary directory: the runtime and state directories are set to it for
-- this process, so the entry points that find their own never touch the ones of the console on this PC.

local failures, count = 0, 0
local function check(name, cond, extra)
  count = count + 1
  if not cond then
    failures = failures + 1
    print("FAIL " .. name .. (extra and (": " .. tostring(extra)) or ""))
  end
end

-- a small JSON codec standing in for Millennium's json module
local json = {}
function json.decode(s)
  local pos = 1
  local function ws() pos = s:find("%S", pos) or #s + 1 end
  local value
  local function str()
    local out, i = {}, pos + 1
    while true do
      local c = s:sub(i, i)
      if c == "" then error("unterminated string") end
      if c == '"' then pos = i + 1; return table.concat(out) end
      if c == "\\" then
        local n = s:sub(i + 1, i + 1)
        local map = { n = "\n", t = "\t", r = "\r", b = "\b", f = "\f", ["/"] = "/", ["\\"] = "\\", ['"'] = '"' }
        if n == "u" then out[#out + 1] = "?"; i = i + 6 else out[#out + 1] = map[n] or n; i = i + 2 end
      else out[#out + 1] = c; i = i + 1 end
    end
  end
  function value()
    ws()
    local c = s:sub(pos, pos)
    if c == "{" then
      local t = {}
      pos = pos + 1; ws()
      if s:sub(pos, pos) == "}" then pos = pos + 1; return t end
      while true do
        ws(); local k = str(); ws()
        if s:sub(pos, pos) ~= ":" then error("colon") end
        pos = pos + 1; t[k] = value(); ws()
        local d = s:sub(pos, pos); pos = pos + 1
        if d == "}" then return t elseif d ~= "," then error("object") end
      end
    elseif c == "[" then
      local t = {}
      pos = pos + 1; ws()
      if s:sub(pos, pos) == "]" then pos = pos + 1; return t end
      while true do
        t[#t + 1] = value(); ws()
        local d = s:sub(pos, pos); pos = pos + 1
        if d == "]" then return t elseif d ~= "," then error("array") end
      end
    elseif c == '"' then return str()
    elseif s:sub(pos, pos + 3) == "true" then pos = pos + 4; return true
    elseif s:sub(pos, pos + 4) == "false" then pos = pos + 5; return false
    elseif s:sub(pos, pos + 3) == "null" then pos = pos + 4; return nil
    else
      local num = s:match("^-?%d+%.?%d*[eE]?[+-]?%d*", pos)
      if not num or num == "" then error("bad json at " .. pos) end
      pos = pos + #num; return tonumber(num)
    end
  end
  local v = value(); ws()
  if pos <= #s then error("trailing data") end
  return v
end
function json.encode(v)
  local t = type(v)
  if t == "string" then return '"' .. v:gsub('[%c"\\]', function(c) return string.format("\\u%04x", c:byte()) end) .. '"' end
  if t == "number" or t == "boolean" then return tostring(v) end
  if t == "table" then
    local parts = {}
    if #v > 0 then
      for i = 1, #v do parts[i] = json.encode(v[i]) end
      return "[" .. table.concat(parts, ",") .. "]"
    end
    for k, x in pairs(v) do parts[#parts + 1] = json.encode(tostring(k)) .. ":" .. json.encode(x) end
    table.sort(parts)
    return "{" .. table.concat(parts, ",") .. "}"
  end
  return "null"
end

local logged = {}
local fake_logger = {}
function fake_logger:info(m) end
function fake_logger:warn(m) logged[#logged + 1] = m end
function fake_logger:error(m) logged[#logged + 1] = m end

local http_calls = {}
local http_answer = { status = 200, body = "" }

package.preload["logger"] = function() return fake_logger end
package.preload["millennium"] = function() return { ready = function() end } end
package.preload["json"] = function() return json end
package.preload["fs"] = function()
  return { create_directories = function(p) os.execute("mkdir -p '" .. p .. "'") return true end }
end
package.preload["http"] = function()
  return { get = function(url, opts) http_calls[#http_calls + 1] = { url = url, opts = opts } return http_answer end }
end

local tmp = os.tmpname(); os.remove(tmp)
local ffi = require("ffi")
ffi.cdef("int setenv(const char *name, const char *value, int overwrite);")
for name, sub in pairs({ XDG_RUNTIME_DIR = "/run", XDG_STATE_HOME = "/state" }) do
  os.execute("mkdir -p '" .. tmp .. sub .. "'")
  ffi.C.setenv(name, tmp .. sub, 1)
end

local mod = assert(loadfile("backend/main.lua"))()

local function readfile(p)
  local f = io.open(p, "rb")
  if not f then return nil end
  local s = f:read("*a"); f:close(); return s
end
local function writefile(p, s) local f = assert(io.open(p, "wb")); f:write(s); f:close() end
local function exists(p) local f = io.open(p, "rb"); if f then f:close() return true end return false end

local dir = tmp .. "/lutris-console/steam"
os.execute("mkdir -p '" .. dir .. "'")

local payload = '{"v":1,"at":1700000000000,"ack":null,"actions":[],"running":[]}'

-- state.json: written, plugin version in front, empty lists stay lists, no temporary file left
local r = mod._report(payload, dir)
check("report returns null with no answer", r == "null", r)
local st = readfile(dir .. "/state.json")
check("state.json written", st ~= nil)
local d = json.decode(st)
check("state.json is valid json with the plugin version", d.plugin == "0.4.2" and d.v == 1 and d.at == 1700000000000, st)
check("empty lists stay lists", st:find('"actions":[]', 1, true) and st:find('"running":[]', 1, true), st)
check("no tmp left", not exists(dir .. "/state.json.tmp"))

-- a state with content keeps it
local rich = '{"v":1,"at":5,"ack":"abc","actions":[{"id":"7","appid":10,"eulas":[{"id":"e","text":"a\\nb"}]}],"running":[10]}'
mod._report(rich, dir)
local d2 = json.decode(readfile(dir .. "/state.json"))
check("content kept", d2.ack == "abc" and d2.actions[1].eulas[1].text == "a\nb" and d2.running[1] == 10)

-- an empty object still gives a valid state
mod._report("{}", dir)
check("empty object", json.decode(readfile(dir .. "/state.json")).plugin == "0.4.2")

local function nowms() return string.format("%d", os.time() * 1000) end
-- the answer is handed over once and deleted
writefile(dir .. "/answer.json", '{"v":1,"id":"7","do":"eula-accept","nonce":"n123","at":' .. nowms() .. '}')
local a = mod._report(payload, dir)
local ad = json.decode(a)
check("answer handed back", ad["do"] == "eula-accept" and ad.nonce == "n123" and ad.id == "7", a)
check("answer.json deleted", not exists(dir .. "/answer.json") and not exists(dir .. "/answer.json.taken"))
check("answer not handed twice", mod._report(payload, dir) == "null")

-- an answer written while the previous one is being taken is not lost (new file after rename)
writefile(dir .. "/answer.json", '{"v":1,"id":"7","do":"skip-shaders","nonce":"n2","at":' .. nowms() .. '}')
check("second answer", json.decode(mod._report(payload, dir)).nonce == "n2")

-- malformed answers are dropped
writefile(dir .. "/answer.json", "{oops")
check("malformed answer ignored", mod._report(payload, dir) == "null")
check("malformed answer removed", not exists(dir .. "/answer.json"))
writefile(dir .. "/answer.json", '{"id":"1"}')
check("answer without do/nonce ignored", mod._report(payload, dir) == "null")

-- bad payloads write nothing
local before = readfile(dir .. "/state.json")
check("bad payload", mod._report("not json", dir) == "null")
check("non-string payload", mod._report(nil, dir) == "null")
check("bad payload leaves the state", readfile(dir .. "/state.json") == before)

-- the global entry point never raises
check("global Report", type(Report) == "function" and Report(payload) ~= nil)
check("global Report survives garbage", Report(42) == "null")

-- a change of the remembered start comes the same way, after the answers
local kept = tmp .. "/state/lutris-console/steam-plugin"
check("the files that stay are in the state directory", mod._originals_dir() == kept, mod._originals_dir())
os.execute("mkdir -p '" .. kept .. "'")
local wish = kept .. "/start-wishes.json"
writefile(wish, '{"v":1,"apps":{"1234560":1}}')
writefile(mod._state_dir() .. "/answer.json", '{"v":1,"id":"7","do":"cancel","nonce":"first","at":' .. nowms() .. '}')
check("the answer goes first", json.decode(Report(payload)).nonce == "first" and exists(wish))
local w = json.decode(Report(payload))
check("then the changes", w["do"] == "start-wishes" and w.apps["1234560"] == 1)
check("they are kept until Steam has them", not exists(wish) and exists(wish .. ".taken"))
check("handed over once", Report(payload) == "null")
mod._reload_wishes()
check("what an earlier session left is handed over again", json.decode(Report(payload)).apps["1234560"] == 1)
writefile(wish, '{"v":1,"apps":{"1234560":-1,"620":2}}')
local w2 = json.decode(Report(payload))
check("a newer file takes the older one's place", w2.apps["1234560"] == -1 and w2.apps["620"] == 2 and not exists(wish))
check("done", DoneWishes() == "true" and not exists(wish .. ".taken") and Report(payload) == "null")
mod._reload_wishes()
check("nothing is left for the next session", Report(payload) == "null")
writefile(wish, '{"v":1,"apps":{"x":1,"5":"1"}}')
check("a file without a change goes", Report(payload) == "null" and not exists(wish) and not exists(wish .. ".taken"))
writefile(wish, "{oops")
check("so does a broken one", Report(payload) == "null" and not exists(wish) and not exists(wish .. ".taken"))
check("a report into another directory leaves them alone", (function()
  writefile(wish, '{"v":1,"apps":{"1234560":1}}')
  local out = mod._report(payload, dir)
  os.remove(wish)
  return out == "null"
end)())

-- html to text
local html = '<html><head><style>p{color:red}</style><SCRIPT type="x">var a = "<b>";</SCRIPT></head><body><h1>Terms</h1><p>You &amp; we agree&nbsp;to <b>this</b>.</p><!-- c --><div>Line&#65;</div><br>End</body></html>'
local txt = mod._html_to_text(html)
check("html text content", txt:find("Terms", 1, true) and txt:find("You & we agree to this.", 1, true) and txt:find("LineA", 1, true), txt)
check("scripts and styles dropped", not txt:find("color:red", 1, true) and not txt:find("var a", 1, true) and not txt:find("<", 1, true), txt)
check("block ends are line breaks", txt:find("Terms\n", 1, true) ~= nil, txt)
check("steam markup goes, own brackets stay",
  mod._html_to_text("[h1]Title[/h1][b]Bold[/b] text [list][*]one\n[*] two[/list] [URL=https://x.y/z]link[/url] [Section 2] [sic]")
    == "Title\nBold text\n\226\128\162 one\n\226\128\162 two\nlink [Section 2] [sic]")
local big = mod._html_to_text("<p>" .. string.rep("é", 10) .. "</p>", 5)
check("cap keeps characters whole", #big == 4 and big == "éé", big)
check("cap size", #mod._html_to_text(string.rep("x", 300000)) == 200 * 1024)

-- FetchText
http_answer = { status = 200, body = '{"content":"<p>Agreement &amp; terms</p>"}' }
local ft = json.decode(FetchText('{"url":"http://example.com/eula","lang":"german"}'))
check("FetchText ok", ft.ok == true and ft.text == "Agreement & terms", ft.text)
check("FetchText asks as Steam does", http_calls[#http_calls].url == "https://example.com/eula?eulaLang=german&json=1", http_calls[#http_calls].url)
check("eula_url keeps a query", mod._eula_url("https://e.com/a?x=1", nil) == "https://e.com/a?x=1&eulaLang=english&json=1")
http_answer = { status = 200, body = "<html><body>Store page</body></html>" }
check("FetchText refuses a body that is not the JSON", json.decode(FetchText('{"url":"https://example.com/eula"}')).ok == false)
http_answer = { status = 404, body = "" }
check("FetchText 404", json.decode(FetchText('{"url":"https://example.com/x"}')).ok == false)
local n = #http_calls
check("FetchText refuses non-http urls", json.decode(FetchText('{"url":"file:///etc/passwd"}')).ok == false and #http_calls == n)
check("FetchText survives garbage", FetchText("zzz") == '{"ok":false}')

-- an answer without "at" is dropped
writefile(dir .. "/answer.json", '{"v":1,"id":"1","do":"eula-accept","nonce":"noat"}')
check("answer without at dropped", mod._report(payload, dir) == "null")
check("answer without at removed", not exists(dir .. "/answer.json"))
-- a stale answer is dropped, a fresh one kept, leftovers are cleared at load
writefile(dir .. "/answer.json", '{"v":1,"id":"1","do":"eula-accept","nonce":"old","at":1000}')
check("stale answer dropped", mod._report(payload, dir) == "null")
check("stale answer removed", not exists(dir .. "/answer.json"))
writefile(dir .. "/answer.json", '{"v":1,"id":"1","do":"cancel","nonce":"new","at":' .. string.format("%d", os.time() * 1000) .. '}')
check("fresh answer kept", mod._report(payload, dir) ~= "null")
writefile(dir .. "/answer.json", '{"v":1,"id":"1","do":"eula-accept","nonce":"left"}')
mod._clear_answers(dir)
check("on_load clears a leftover answer", not exists(dir .. "/answer.json"))

-- inside the container the host's runtime directory is under the host root mount
local hostroot = tmp .. "/hostroot"
os.execute("mkdir -p '" .. hostroot .. "/run/user/1000'")
local saved = os.getenv("XDG_RUNTIME_DIR")
mod._set_host_root(tmp .. "/no-such-root")
if saved and saved ~= "" then
  check("state_dir outside a container", mod._state_dir() == saved .. "/lutris-console/steam", mod._state_dir())
end
-- XDG_RUNTIME_DIR cannot be set from Lua, so the container case is checked through the probe on the real value
if saved and saved ~= "" then
  os.execute("mkdir -p '" .. hostroot .. saved .. "'")
  mod._set_host_root(hostroot)
  check("state_dir under the host root", mod._state_dir() == hostroot .. saved .. "/lutris-console/steam", mod._state_dir())
end
mod._set_host_root("/run/host/root")

-- the directory follows XDG_RUNTIME_DIR
local xdg = os.getenv("XDG_RUNTIME_DIR")
if xdg and xdg ~= "" then
  check("state_dir", mod._state_dir() == xdg .. "/lutris-console/steam", mod._state_dir())
end

-- Launcher: the launch wrapper's words ------------------------------------------------------------------
local home = tmp .. "/home"
local ELF = "\127ELF"
mod._set_system_bin(tmp .. "/usr-bin") -- a package on this PC must not answer for the tests
os.execute("mkdir -p '" .. home .. "/.local/bin'")
check("no wrapper installed gives nothing", mod._launcher_words("1091500", home) == "")
writefile(home .. "/.local/bin/lco-steam-env", ELF .. "fake program body")
check("wrapper words", mod._launcher_words("1091500", home) == "'" .. home .. "/.local/bin/lco-steam-env' --appid=1091500", mod._launcher_words("1091500", home))
check("number app id", mod._launcher_words(730, home) == "'" .. home .. "/.local/bin/lco-steam-env' --appid=730")
check("bad app id gives nothing", mod._launcher_words("1; rm", home) == "" and mod._launcher_words(nil, home) == "" and mod._launcher_words({}, home) == "")
check("a relative or quoted home gives nothing", mod._launcher_words("1", "rel/home") == "" and mod._launcher_words("1", "/a'b") == "")
-- a file that cannot be started gives no words: empty, text, a directory, a name that is a bad head
local bad_home = tmp .. "/badhome"
local bad_path = bad_home .. "/.local/bin/lco-steam-env"
os.execute("mkdir -p '" .. bad_home .. "/.local/bin'")
writefile(bad_path, "")
check("an empty wrapper file gives nothing", mod._launcher_words("1", bad_home) == "")
writefile(bad_path, "#!/bin/sh\nexec true\n")
check("a text wrapper file gives nothing", mod._launcher_words("1", bad_home) == "")
writefile(bad_path, "\127EL")
check("a short head gives nothing", mod._launcher_words("1", bad_home) == "")
os.remove(bad_path)
os.execute("mkdir -p '" .. bad_path .. "'")
check("a directory at the wrapper's path gives nothing", mod._launcher_words("1", bad_home) == "")
os.execute("rmdir '" .. bad_path .. "'")
-- only on the host (the backend inside Steam's container sees it under the host root)
local hroot = tmp .. "/hostroot2"
local hhome = "/home-only-on-host"
os.execute("mkdir -p '" .. hroot .. hhome .. "/.local/bin'")
writefile(hroot .. hhome .. "/.local/bin/lco-steam-env", ELF .. "fake program body")
mod._set_host_root(hroot)
check("wrapper seen through the host root, host path given", mod._launcher_words("7", hhome) == "'" .. hhome .. "/.local/bin/lco-steam-env' --appid=7", mod._launcher_words("7", hhome))
mod._set_host_root("/run/host/root")
-- a system package's wrapper: used when the home has none, after the home's own
os.execute("mkdir -p '" .. tmp .. "/usr-bin'")
writefile(tmp .. "/usr-bin/lco-steam-env", ELF .. "fake program body")
check("the package's wrapper", mod._launcher_words("7", bad_home) == "'" .. tmp .. "/usr-bin/lco-steam-env' --appid=7", mod._launcher_words("7", bad_home))
check("the home's wrapper comes first", mod._launcher_words("7", home) == "'" .. home .. "/.local/bin/lco-steam-env' --appid=7", mod._launcher_words("7", home))
os.execute("rm -r '" .. tmp .. "/usr-bin'")
check("global Launcher never raises", Launcher(nil) == "" and Launcher("zzz") == "" and type(Launcher('{"appid":"1"}')) == "string")

-- the originals store ----------------------------------------------------------------------------------
local odir = tmp .. "/originals"
os.execute("mkdir -p '" .. odir .. "'")
check("no originals at first", mod._list_originals(odir) == "{}" and mod._take_original('{"appid":"1"}', odir) == "null")
check("save original", mod._save_original('{"appid":"1091500","original":"-novid %command%","set":"PRESENTMON_LAYER=1 -novid %command%"}', odir) == "true")
check("save an empty original", mod._save_original('{"appid":208650,"original":"","set":"PRESENTMON_LAYER=1 %command%"}', odir) == "true")
local lst = json.decode(mod._list_originals(odir))
check("list shows both", lst["1091500"] and lst["1091500"].original == "-novid %command%" and lst["208650"] and lst["208650"].original == "", mod._list_originals(odir))
check("the first original stands on a second save",
  mod._save_original('{"appid":"1091500","original":"PRESENTMON_LAYER=1 -novid %command%","set":"X"}', odir) == "true"
    and json.decode(mod._list_originals(odir))["1091500"].original == "-novid %command%")
local took = json.decode(mod._take_original('{"appid":"1091500"}', odir))
check("take returns original and set", took.original == "-novid %command%" and took.set == "X", mod._take_original("{}", odir))
check("take removes it", mod._take_original('{"appid":"1091500"}', odir) == "null" and json.decode(mod._list_originals(odir))["1091500"] == nil)
check("save refuses bad input", mod._save_original('{"appid":"x","original":"","set":""}', odir) == "false"
  and mod._save_original('{"appid":"1"}', odir) == "false" and mod._save_original("zzz", odir) == "false")
mod._take_original('{"appid":"208650"}', odir)
check("store file removed when empty", not exists(odir .. "/originals.json"))
writefile(odir .. "/originals.json", "{oops")
check("malformed store reads as empty", mod._list_originals(odir) == "{}")
check("global originals functions never raise", SaveOriginal(nil) == "false" and TakeOriginal(nil) == "null" and type(ListOriginals()) == "string")

-- the ways to start ------------------------------------------------------------------------------------
local ways = '[{"index":0,"type":1,"vr":false,"token":"#Steam_LaunchOption_Game","text":"Play X"},{"index":1,"type":16,"vr":true,"token":"","text":"VR"}]'
local starts = kept .. "/starts.json"
local function kept_starts() return json.decode(readfile(starts)).apps end
check("a game's ways are kept", SaveStart('{"appid":1234560,"start":-1,"options":' .. ways .. '}') == "true"
  and kept_starts()["1234560"].start == -1 and kept_starts()["1234560"].options[2].text == "VR"
  and kept_starts()["1234560"].options[2].vr == true and kept_starts()["1234560"].options[1].index == 0, readfile(starts))
check("a second game stands beside it", SaveStart('{"appid":"620","start":1,"options":' .. ways .. '}') == "true"
  and kept_starts()["620"].start == 1 and kept_starts()["1234560"].start == -1)
check("the newest counts", SaveStart('{"appid":1234560,"start":1,"options":' .. ways .. '}') == "true" and kept_starts()["1234560"].start == 1)
check("a game with one way left has nothing to choose", SaveStart('{"appid":620,"start":-1,"options":[{"index":0}]}') == "true" and kept_starts()["620"] == nil)
check("the last one takes the file with it", SaveStart('{"appid":1234560,"start":-1,"options":[]}') == "true" and not exists(starts))
check("a game that was not there writes nothing", SaveStart('{"appid":1,"start":-1,"options":[]}') == "true" and not exists(starts))
writefile(starts, "{oops")
check("a broken file is written anew", SaveStart('{"appid":5,"start":0,"options":' .. ways .. '}') == "true" and kept_starts()["5"].start == 0)
check("bad input is refused", SaveStart(nil) == "false" and SaveStart("zzz") == "false" and SaveStart('{"appid":"x","options":[]}') == "false"
  and SaveStart('{"appid":1}') == "false")

-- friends and chat --------------------------------------------------------------------------------------
local sdir = tmp .. "/social"
os.execute("mkdir -p '" .. sdir .. "'")
check("nobody asks: nothing is written for an empty payload", mod._social("", sdir) == '{"console":null,"overlay":null}' and not exists(sdir .. "/social.json"))
check("the payload is the file", mod._social('{"rev":1,"friends":[]}', sdir) ~= "null" and readfile(sdir .. "/social.json") == '{"rev":1,"friends":[]}')
writefile(sdir .. "/ask-console.json", '{"v":1,"at":5,"takes":[],"cmds":[]}')
check("an ask comes back as it is, empty lists too", mod._social("", sdir) == '{"console":{"v":1,"at":5,"takes":[],"cmds":[]},"overlay":null}', mod._social("", sdir))
check("it is not taken away", exists(sdir .. "/ask-console.json"))
writefile(sdir .. "/ask-overlay.json", '{"v":1,"at":6}')
check("both askers", json.decode(mod._social("", sdir)).overlay.at == 6)
writefile(sdir .. "/ask-overlay.json", '{"v":1,"at":')
check("a broken ask counts as none", mod._social("", sdir):sub(-15) == '"overlay":null}' and json.decode(mod._social("", sdir)).console.at == 5)
writefile(sdir .. "/ask-overlay.json", "[1,2]")
check("a list is no ask", mod._social("", sdir):sub(-15) == '"overlay":null}')
writefile(sdir .. "/ask-overlay.json", '{"x":"' .. string.rep("a", 300 * 1024) .. '"}')
check("a huge ask counts as none", mod._social("", sdir):sub(-15) == '"overlay":null}')
check("a huge payload is refused", mod._social(string.rep("a", 5 * 1024 * 1024), sdir) == "null" and readfile(sdir .. "/social.json") == '{"rev":1,"friends":[]}')
mod._clear_answers(sdir)
check("another Steam's chats go at the start", not exists(sdir .. "/social.json") and exists(sdir .. "/ask-console.json"))
check("the global one writes in the user's own directory", type(Social("")) == "string")
do
  local real = os.getenv
  os.getenv = function(n) if n == "XDG_RUNTIME_DIR" then return nil end return real(n) end
  check("without a private directory the whole part is off", Social('{"rev":1}') == "null")
  os.getenv = real
end

os.execute("rm -rf '" .. tmp .. "'")
print(string.format("%d checks, %d failed", count, failures))
os.exit(failures == 0 and 0 or 1)
