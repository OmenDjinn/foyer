-- lutris-console, the Lua side of the console's Steam bridge.
--
-- The frontend (SharedJSContext) calls Report(payload) at its heartbeat. The payload is the state as JSON
-- ({"v":1,"at":<ms>,"ack":..,"actions":[..],"running":[..]}); this writes it, with the plugin version added,
-- to $XDG_RUNTIME_DIR/lutris-console/steam/state.json (a temporary file, then a rename, so a reader never
-- sees half a file). It then hands back the console's answer: answer.json is renamed away, read, deleted and
-- returned (a JSON string, or "null" when there is none). The frontend performs it once and reports the
-- answer's nonce as `ack`.
--
-- FetchText(payload) is the fallback to read an agreement when the page's own fetch is refused.
--
-- Launch wrapper: Launcher(payload) hands back the words the frontend puts in front of a Steam game's launch
-- options for one launch (the console's lco-steam-env, see the README); SaveOriginal / TakeOriginal /
-- ListOriginals keep the launch options the frontend replaced, so a Steam crash can be undone at the next load.
--
-- Which way to start: SaveStart keeps what the frontend learned about a game with more than one launch option (the
-- options, and the one Steam remembers) in starts.json, for the console's menu. When the user changes the remembered
-- one there, the console writes start-wishes.json; Report hands that over, DoneWishes says Steam has it.
--
-- Friends, chat and pop-ups (docs/steam-friends.md): Social(payload) writes social.json when the frontend has
-- something new (an empty payload: nothing new) and hands back what Foyer asks, {"console":..,"overlay":..}. Chats
-- are private: without the user's own runtime directory it does nothing and says "null".

local logger = require("logger")
local millennium = require("millennium")
local json = require("json")
local ok_fs, fs = pcall(require, "fs")
local ok_http, http = pcall(require, "http")
if not ok_fs then fs = nil end
if not ok_http then http = nil end

local VERSION = "0.4.2"
local MAX_STATE_BYTES = 1024 * 1024
local MAX_TEXT_BYTES = 200 * 1024
local MAX_ANSWER_AGE_MS = 15000
local MAX_SOCIAL_BYTES = 4 * 1024 * 1024
local MAX_ASK_BYTES = 256 * 1024

local function log_warn(msg)
  pcall(function() logger:warn(msg) end)
end

-- The numeric user id from /proc, for the /tmp fallback directory.
local function current_uid()
  local f = io.open("/proc/self/status", "r")
  if not f then return os.getenv("UID") or "0" end
  local text = f:read("*a") or ""
  f:close()
  return text:match("Uid:%s*(%d+)") or os.getenv("UID") or "0"
end

-- Inside Steam's pressure-vessel container the host's root is mounted here, and /run/user/<uid> is a private
-- tmpfs: the host's runtime directory is only reachable under this prefix.
local host_root = "/run/host/root"
local system_bins = { "/usr/local/bin", "/usr/bin" } -- where a system install puts the launch wrapper

local function is_dir(path)
  local f = io.open(path .. "/.", "r")
  if not f then return false end
  f:close()
  return true
end

-- The protocol directory, the same one the console computes (steam_bridge::dir). In the container the
-- runtime directory is taken from the host's side of the mount.
local function state_dir()
  local rt = os.getenv("XDG_RUNTIME_DIR")
  if rt and rt ~= "" then
    local host = host_root .. rt
    if is_dir(host) then rt = host end
    return rt .. "/lutris-console/steam"
  end
  return "/tmp/lutris-console-" .. current_uid() .. "/steam"
end

-- Whether that directory is the user's own (not the shared /tmp fallback).
local function is_private()
  local rt = os.getenv("XDG_RUNTIME_DIR")
  return rt ~= nil and rt ~= ""
end

local function ensure_dir(path)
  if fs and fs.create_directories then
    local ok = pcall(fs.create_directories, path)
    if ok then return end
  end
  os.execute("mkdir -p '" .. path:gsub("'", "'\\''") .. "'")
end

-- Writes text to path through path..".tmp" and a rename.
local function write_atomic(path, text)
  local tmp = path .. ".tmp"
  local f, err = io.open(tmp, "wb")
  if not f then return nil, err end
  local ok, werr = f:write(text)
  f:close()
  if not ok then
    os.remove(tmp)
    return nil, werr
  end
  local rok, rerr = os.rename(tmp, path)
  if not rok then
    os.remove(tmp)
    return nil, rerr
  end
  return true
end

-- Takes the console's answer: renames answer.json away first, so one the console writes meanwhile is a new
-- file and is not lost, then reads and deletes the renamed one. Returns the JSON text, or "null".
local function take_answer(dir)
  local path = dir .. "/answer.json"
  local taken = dir .. "/answer.json.taken"
  local probe = io.open(path, "rb")
  if not probe then return "null" end
  probe:close()
  if not os.rename(path, taken) then return "null" end
  local f = io.open(taken, "rb")
  if not f then return "null" end
  local text = f:read("*a") or ""
  f:close()
  os.remove(taken)
  local ok, v = pcall(json.decode, text)
  if not ok or type(v) ~= "table" or type(v["do"]) ~= "string" or type(v.nonce) ~= "string" then
    log_warn("ignored a malformed answer.json")
    return "null"
  end
  -- an answer that does not say when it was issued, or is old, is dropped
  local issued = tonumber(v.at)
  if not issued or math.abs(os.time() * 1000 - issued) > MAX_ANSWER_AGE_MS then
    log_warn("ignored a stale answer.json")
    return "null"
  end
  return text
end

-- The state the frontend sent, with the plugin version put in front. The payload is spliced as text so
-- empty lists stay lists ("[]"), which a decode and encode round trip would not keep.
local function build_state(payload)
  if type(payload) ~= "string" or #payload > MAX_STATE_BYTES then return nil end
  local ok, v = pcall(json.decode, payload)
  if not ok or type(v) ~= "table" then return nil end
  local body = payload:match("^%s*{(.*)}%s*$")
  if not body then return nil end
  local head = '{"plugin":"' .. VERSION .. '"'
  if body:match("^%s*$") then return head .. "}" end
  return head .. "," .. body .. "}"
end

local originals_dir, take_wishes -- below, with the files that outlive a session

local function report(payload, dir, kept)
  if not dir then
    dir, kept = state_dir(), originals_dir()
  end
  local text = build_state(payload)
  if not text then
    log_warn("Report: bad payload")
    return "null"
  end
  ensure_dir(dir)
  local ok, err = write_atomic(dir .. "/state.json", text)
  if not ok then
    log_warn("Report: could not write state.json: " .. tostring(err))
  end
  local answer = take_answer(dir)
  if answer ~= "null" or not kept then return answer end
  return take_wishes(kept)
end

-- Report(payload): payload is a JSON string. Returns the console's answer as JSON text or "null".
function Report(payload)
  local ok, res = pcall(report, payload)
  if not ok then
    log_warn("Report failed: " .. tostring(res))
    return "null"
  end
  return res
end

-- The text of a small JSON file whose content is an object, or "null".
local function read_ask(path)
  local f = io.open(path, "rb")
  if not f then return "null" end
  local text = f:read(MAX_ASK_BYTES + 1) or ""
  f:close()
  if #text > MAX_ASK_BYTES then return "null" end
  local ok, v = pcall(json.decode, text)
  if not ok or type(v) ~= "table" or not text:match("^%s*{") then return "null" end
  return text
end

-- What Foyer's console and its overlay over a game ask, spliced as text (each has one writer, nothing is taken away:
-- an order is repeated until the frontend has answered it in social.json).
local function social(payload, dir)
  if not dir then
    if not is_private() then return "null" end
    dir = state_dir()
  end
  if type(payload) == "string" and payload ~= "" then
    if #payload > MAX_SOCIAL_BYTES then
      log_warn("Social: too much to write")
      return "null"
    end
    ensure_dir(dir)
    local ok, err = write_atomic(dir .. "/social.json", payload)
    if not ok then
      log_warn("Social: could not write social.json: " .. tostring(err))
      return "null"
    end
  end
  return '{"console":' .. read_ask(dir .. "/ask-console.json") .. ',"overlay":' .. read_ask(dir .. "/ask-overlay.json") .. "}"
end

-- Text of an HTML page: scripts and styles dropped, block ends as line breaks, tags removed, the usual
-- entities decoded, white space tidied, cut at max bytes on a character boundary.
local function html_to_text(html, max)
  max = max or MAX_TEXT_BYTES
  local function ci(word)
    local out = ""
    for i = 1, #word do
      local c = word:sub(i, i)
      out = out .. "[" .. c:upper() .. c:lower() .. "]"
    end
    return out
  end
  local function drop(s, tag)
    return (s:gsub("<" .. ci(tag) .. ".-</" .. ci(tag) .. ">", ""))
  end
  local s = html
  s = drop(s, "script")
  s = drop(s, "style")
  s = s:gsub("<!%-%-.-%-%->", "")
  s = s:gsub("<[bB][rR][^>]*>", "\n")
  s = s:gsub("</[pP][^>]*>", "\n")
  s = s:gsub("</[dD][iI][vV][^>]*>", "\n")
  s = s:gsub("</[lL][iI][^>]*>", "\n")
  s = s:gsub("</[hH]%d[^>]*>", "\n")
  s = s:gsub("<[^>]*>", "")
  s = s:gsub("&nbsp;", " ")
  s = s:gsub("&lt;", "<")
  s = s:gsub("&gt;", ">")
  s = s:gsub("&quot;", '"')
  s = s:gsub("&#39;", "'")
  s = s:gsub("&#(%d+);", function(n)
    local c = tonumber(n)
    if c and c < 128 then return string.char(c) end
    if c and utf8 then return utf8.char(c) end
    return ""
  end)
  s = s:gsub("&amp;", "&")
  -- Steam's own markup ([b], [h1], [list][*], [url=...]): only its known tags, other words in square
  -- brackets are the agreement's own
  s = s:gsub("%s*%[%*%]%s*", "\n\226\128\162 ")
  s = s:gsub("%[[bBhH][rR]%s*/?%]", "\n")
  s = s:gsub("%[/[hH]%d%]", "\n")
  for _, tag in ipairs({ "p", "list", "olist", "quote", "code", "table", "tr" }) do
    s = s:gsub("%[/" .. ci(tag) .. "%]", "\n")
  end
  s = s:gsub("%[/?[hH]%d%]", "")
  for _, tag in ipairs({ "b", "i", "u", "s", "strike", "p", "list", "olist", "quote", "code", "noparse", "spoiler",
    "table", "tr", "th", "td", "url", "img", "center", "color", "size", "font" }) do
    s = s:gsub("%[/?" .. ci(tag) .. "%]", "")
    s = s:gsub("%[" .. ci(tag) .. "=[^%]\n]*%]", "")
  end
  s = s:gsub("\r", "")
  s = s:gsub("[ \t]+", " ")
  s = s:gsub(" ?\n ?", "\n")
  s = s:gsub("\n\n\n+", "\n\n")
  s = s:gsub("^%s+", ""):gsub("%s+$", "")
  if #s > max then
    local cut = max
    -- do not cut inside a multi-byte character
    while cut > 0 and s:byte(cut + 1) and s:byte(cut + 1) >= 0x80 and s:byte(cut + 1) < 0xC0 do
      cut = cut - 1
    end
    s = s:sub(1, cut)
  end
  return s
end

-- The address Steam's own loader reads: https, the language and json=1 added.
local function eula_url(url, lang)
  url = url:gsub("^http://", "https://")
  lang = tostring(lang or "english"):gsub("[^%w_%-]", "")
  if lang == "" then lang = "english" end
  local sep = url:find("?", 1, true) and "&" or "?"
  return url .. sep .. "eulaLang=" .. lang .. "&json=1"
end

-- FetchText(payload): payload is {"url":"..","lang":".."}; returns {"ok":true,"text":".."} or {"ok":false}.
-- The reply must be the JSON Steam reads ({"content":"<html>"}); any other body is not the agreement.
function FetchText(payload)
  local ok, res = pcall(function()
    local req = json.decode(payload)
    local url = type(req) == "table" and req.url
    if type(url) ~= "string" or not url:match("^https?://") or not http then
      return json.encode({ ok = false })
    end
    local response = http.get(eula_url(url, req.lang), {
      timeout = 10,
      follow_redirects = true,
      headers = { ["User-Agent"] = "Foyer/" .. VERSION },
    })
    if not response or response.status ~= 200 or type(response.body) ~= "string" then
      return json.encode({ ok = false })
    end
    local dok, body = pcall(json.decode, response.body)
    if not dok or type(body) ~= "table" or type(body.content) ~= "string" then
      return json.encode({ ok = false })
    end
    local text = html_to_text(body.content)
    if text == "" then return json.encode({ ok = false }) end
    return json.encode({ ok = true, text = text })
  end)
  if not ok then
    log_warn("FetchText failed: " .. tostring(res))
    return '{"ok":false}'
  end
  return res
end

local function app_key(appid)
  if type(appid) == "number" then return string.format("%d", appid) end
  if type(appid) == "string" and appid:match("^%d+$") then return appid end
  return nil
end

-- payload is a JSON string {"appid":..} (a table or a bare id is taken too)
local function payload_table(payload)
  if type(payload) == "table" then return payload end
  if type(payload) ~= "string" then return nil end
  local ok, v = pcall(json.decode, payload)
  if ok and type(v) == "table" then return v end
  if ok and type(v) == "number" then return { appid = v } end
  if payload:match("^%d+$") then return { appid = payload } end
  return nil
end

local function read_all(path)
  local f = io.open(path, "rb")
  if not f then return nil end
  local text = f:read("*a")
  f:close()
  return text
end

-- The launch wrapper -------------------------------------------------------------------------------------

local WRAPPER = "lco-steam-env"

-- A program the shell can start has to be more than a file that opens: a directory, an empty file, a text file
-- or a file whose first block is not written yet would make every Steam game exit 126 or 127. So the first four
-- bytes must be 0x7F "ELF". (A missing execute bit cannot be seen from Lua; the install script copies the file
-- in atomically with mode 755, so it never shows half written.)
local function program_file(path)
  local f = io.open(path, "rb")
  if not f then return false end
  local head = f:read(4)
  f:close()
  return head == "\127ELF"
end

-- The wrapper's path on the host (Steam runs a game's command there), or nil when it is not installed. This
-- backend may run inside Steam's container, where the host's files are under /run/host/root: both are looked
-- at. A home with a quote in it is refused: the path goes into the options in single quotes.
local function wrapper_path(home)
  home = home or os.getenv("HOME")
  if type(home) ~= "string" or not home:match("^/") or home:find("'", 1, true) then return nil end
  -- the user's own install first, then a system one
  local dirs = { home .. "/.local/bin" }
  for _, dir in ipairs(system_bins) do dirs[#dirs + 1] = dir end
  for _, dir in ipairs(dirs) do
    local path = dir .. "/" .. WRAPPER
    if program_file(path) or program_file(host_root .. path) then return path end
  end
  return nil
end

-- '<path>' --appid=<appid>, or "" when the appid is no number or the wrapper is not installed (a missing
-- program in front of the options would stop the game: exit 127).
local function launcher_words(appid, home)
  local key = app_key(appid)
  if not key then return "" end
  local path = wrapper_path(home)
  if not path then return "" end
  return "'" .. path .. "' --appid=" .. key
end

-- The originals live outside the runtime directory (that one is gone after a reboot, and a freeze is when
-- the launch options are left changed): $XDG_STATE_HOME or ~/.local/state, in lutris-console/steam-plugin.
originals_dir = function()
  local base = os.getenv("XDG_STATE_HOME")
  if not base or base == "" then
    local home = os.getenv("HOME")
    if home and home ~= "" then base = home .. "/.local/state" end
  end
  if not base then return state_dir() end
  return base .. "/lutris-console/steam-plugin"
end

local function load_originals(dir)
  local text = read_all(dir .. "/originals.json")
  if not text then return {} end
  local ok, v = pcall(json.decode, text)
  if not ok or type(v) ~= "table" or type(v.apps) ~= "table" then return {} end
  return v.apps
end

local function store_originals(dir, apps)
  local entries = {}
  for k, e in pairs(apps) do entries[k] = e end
  if next(entries) == nil then
    os.remove(dir .. "/originals.json")
    return true
  end
  ensure_dir(dir)
  return write_atomic(dir .. "/originals.json", json.encode({ v = 1, apps = entries }))
end

-- SaveOriginal({"appid":..,"original":"..","set":".."}): "true" when stored.
local function save_original(payload, dir)
  local req = payload_table(payload)
  local key = req and app_key(req.appid)
  if not key or type(req.original) ~= "string" or type(req.set) ~= "string" then return "false" end
  dir = dir or originals_dir()
  local apps = load_originals(dir)
  -- the first original stands: a second save while one is pending is the already changed options
  if type(apps[key]) ~= "table" then
    apps[key] = { original = req.original, set = req.set }
  else
    apps[key].set = req.set
  end
  return store_originals(dir, apps) and "true" or "false"
end

-- TakeOriginal({"appid":..}): {"original":"..","set":".."} and the entry removed, or "null".
local function take_original(payload, dir)
  local req = payload_table(payload)
  local key = req and app_key(req.appid)
  if not key then return "null" end
  dir = dir or originals_dir()
  local apps = load_originals(dir)
  local e = apps[key]
  if type(e) ~= "table" then return "null" end
  apps[key] = nil
  store_originals(dir, apps)
  if type(e.original) ~= "string" or type(e.set) ~= "string" then return "null" end
  return json.encode({ original = e.original, set = e.set })
end

-- ListOriginals(): {"<appid>":{"original":"..","set":".."},..}, "{}" when none.
local function list_originals(dir)
  local out = {}
  for k, e in pairs(load_originals(dir or originals_dir())) do
    if app_key(k) and type(e) == "table" and type(e.original) == "string" and type(e.set) == "string" then
      out[k] = { original = e.original, set = e.set }
    end
  end
  if next(out) == nil then return "{}" end
  return json.encode(out)
end

-- Which way to start ---------------------------------------------------------------------------------------
--
-- Two files beside the originals, each with one writer. starts.json is this backend's:
-- {"v":1,"apps":{"<appid>":{"start":-1,"options":[{"index":0,"type":1,"vr":false,"token":"..","text":".."},..]}}}.
-- start-wishes.json is the console's: {"v":1,"apps":{"<appid>":<index, or -1 for "ask every time">}}. It is renamed to
-- start-wishes.json.taken while the frontend works on it and removed when Steam has it all, so a change made while
-- Steam is closed, or lost with a Steam that crashed, is still made.

local function load_starts(dir)
  local text = read_all(dir .. "/starts.json")
  if not text then return {} end
  local ok, v = pcall(json.decode, text)
  if not ok or type(v) ~= "table" or type(v.apps) ~= "table" then return {} end
  return v.apps
end

-- SaveStart({"appid":..,"start":..,"options":[..]}): "true" when kept. A game with fewer than two ways has none
-- to choose from: its entry goes.
local function save_start(payload, dir)
  local req = payload_table(payload)
  local key = req and app_key(req.appid)
  if not key or type(req.options) ~= "table" then return "false" end
  dir = dir or originals_dir()
  local apps = load_starts(dir)
  if #req.options >= 2 then
    apps[key] = { start = tonumber(req.start) or -1, options = req.options }
  elseif apps[key] ~= nil then
    apps[key] = nil
  else
    return "true"
  end
  if next(apps) == nil then
    os.remove(dir .. "/starts.json")
    return "true"
  end
  ensure_dir(dir)
  return write_atomic(dir .. "/starts.json", json.encode({ v = 1, apps = apps })) and "true" or "false"
end

local wishes_resumed = false

-- The console's changes as an answer for the frontend, {"do":"start-wishes","apps":{..}}, or "null". The console puts
-- everything that is still open into each file it writes, so a newer file takes the older one's place.
take_wishes = function(dir)
  local path = dir .. "/start-wishes.json"
  local taken = path .. ".taken"
  local first = not wishes_resumed
  wishes_resumed = true
  local probe = io.open(path, "rb")
  if probe then
    probe:close()
    if not os.rename(path, taken) then return "null" end
  elseif not first then
    return "null"
  end
  -- (the first look after a load also takes up what an earlier session left unfinished)
  local text = read_all(taken)
  if not text then return "null" end
  local ok, v = pcall(json.decode, text)
  local apps = {}
  if ok and type(v) == "table" and type(v.apps) == "table" then
    for k, index in pairs(v.apps) do
      if app_key(k) and type(index) == "number" then apps[k] = index end
    end
  end
  if next(apps) == nil then
    log_warn("ignored a start-wishes.json with nothing in it")
    os.remove(taken)
    return "null"
  end
  return json.encode({ ["do"] = "start-wishes", apps = apps })
end

-- DoneWishes(): Steam has the changes the frontend was given.
local function done_wishes(dir)
  os.remove((dir or originals_dir()) .. "/start-wishes.json.taken")
  return "true"
end

local function guarded(name, fallback, fn)
  return function(...)
    local ok, res = pcall(fn, ...)
    if not ok then
      log_warn(name .. " failed: " .. tostring(res))
      return fallback
    end
    return res
  end
end

SaveOriginal = guarded("SaveOriginal", "false", function(payload) return save_original(payload) end)
TakeOriginal = guarded("TakeOriginal", "null", function(payload) return take_original(payload) end)
ListOriginals = guarded("ListOriginals", "{}", function() return list_originals() end)
SaveStart = guarded("SaveStart", "false", function(payload) return save_start(payload) end)
Social = guarded("Social", "null", function(payload) return social(payload) end)
DoneWishes = guarded("DoneWishes", "false", function() return done_wishes() end)
-- Launcher(payload): payload is {"appid":..}; the wrapper's words or "". Never raises.
Launcher = guarded("Launcher", "", function(payload)
  local req = payload_table(payload)
  return launcher_words(req and req.appid)
end)

-- An answer left from before this load is not for anything this session shows: remove it.
local function clear_answers(dir)
  os.remove(dir .. "/answer.json")
  os.remove(dir .. "/answer.json.taken")
  os.remove(dir .. "/social.json") -- another Steam's: its chats and its numbers are not this one's
end

local function on_load()
  pcall(clear_answers, state_dir())
  logger:info("lutris-console bridge " .. VERSION .. " loaded, state in " .. state_dir())
  millennium.ready()
end

local function on_unload() end

local function on_frontend_loaded()
  logger:info("lutris-console: frontend loaded")
end

return {
  on_load = on_load,
  on_unload = on_unload,
  on_frontend_loaded = on_frontend_loaded,
  -- for the tests
  _report = report,
  _social = social,
  _html_to_text = html_to_text,
  _state_dir = state_dir,
  _clear_answers = clear_answers,
  _eula_url = eula_url,
  _set_host_root = function(p) host_root = p end,
  _set_system_bin = function(p) system_bins = { p } end,
  _launcher_words = launcher_words,
  _save_original = save_original,
  _take_original = take_original,
  _list_originals = list_originals,
  _originals_dir = originals_dir,
  _save_start = save_start,
  _take_wishes = take_wishes,
  _done_wishes = done_wishes,
  _reload_wishes = function() wishes_resumed = false end,
}
