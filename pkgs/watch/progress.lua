-- Write "<seconds> <percent>" to the watch-progress file when the video closes.
local out = mp.get_opt("watch-progress")

mp.add_hook("on_unload", 50, function()
  local pos = mp.get_property_number("time-pos")
  local pct = mp.get_property_number("percent-pos")
  if not (out and pos and pct) then return end
  local f = io.open(out, "w")
  if f then
    f:write(string.format("%d %d\n", pos, pct))
    f:close()
  end
end)
