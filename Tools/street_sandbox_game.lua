-- What a street sandbox copies of the player's game when the player opens one (Tools/run_street_social_development.lua):
-- the files and folders of one game. The game's own definition is the authority (OKStreetSocialSaves.inl,
-- OKStreetSaveFiles / OKStreetSaveDirs); Tools/tests/test_sandbox_game_list.lua turns red when this list and that one
-- differ, so a file added on one side only is caught (2026-12-16: the launcher copied 5 of the game's 8 files and none
-- of its 4 folders, and a new sandbox had her lovers without their memories).
local M = {}

M.FILES = { "relationships.json", "relationships.json.bak", "phone.json", "free-talk-log.json", "free-talk-memory.json",
  "songs.json", "roster.json", "heroine-settings.json" }
M.DIRS = { "accounts", "history", "mind", "Photos" }

-- The player's settings, not a game (OKStreetSocialSaves.inl: "Settings belong to the player, not to a game").
M.SETTINGS = { "player.json" }

-- Files the game leaves out of a game when it copies one (OKStreetSaveKeeps): the mind's debug logs and hand backups.
-- Each entry is one condition of the game's rule; a name is left out when every test of one entry holds. Kept the same
-- as the game's by Tools/tests/test_sandbox_game_list.lua.
M.LEFT_OUT = {
  { starts = "trace", ends = ".jsonl" },
  { contains = ".before-" },
}
function M.keeps(name)
  for _, rule in ipairs(M.LEFT_OUT) do
    local hit = true
    if rule.starts and name:sub(1, #rule.starts) ~= rule.starts then hit = false end
    if rule.ends and name:sub(-#rule.ends) ~= rule.ends then hit = false end
    if rule.contains and not name:find(rule.contains, 1, true) then hit = false end
    if hit then return false end
  end
  return true
end

-- Copies the game in `from` to `to` (only what `to` does not have yet). Returns the relative paths copied.
function M.copy(from, to)
  local path = require("ok").path
  local copied = {}
  for _, name in ipairs(M.FILES) do
    local src, dst = path.join(from, name), path.join(to, name)
    if path.is_file(src) and not path.exists(dst) then path.copy(src, dst); copied[#copied + 1] = name end
  end
  for _, dir in ipairs(M.DIRS) do
    local src = path.join(from, dir)
    if path.is_dir(src) and not path.exists(path.join(to, dir)) then
      path.walk(src, function(at, _, files)
        local rel_dir = path.rel(at, src)
        local out_dir = rel_dir == "." and path.join(to, dir) or path.join(to, dir, rel_dir)
        path.mkdir(out_dir, true)
        for _, name in ipairs(files) do
          if M.keeps(name) then
            path.copy(path.join(at, name), path.join(out_dir, name))
            copied[#copied + 1] = dir .. "/" .. (rel_dir == "." and name or rel_dir .. "/" .. name)
          end
        end
      end)
    end
  end
  return copied
end

return M
