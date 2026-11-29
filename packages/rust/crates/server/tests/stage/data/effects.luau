-- An effect module for the tests of the host.
--
-- warm paints (1, 0.5, 0.25) and cool paints (0.1, 0.4, 0.9) on every pixel.
-- spin never returns from a frame, crash raises an error, refuse refuses its
-- creation, and kicks paints the red channel with the count of `kick`
-- events / 10.

local warm = {
  id = "warm",
  name = "Warm",
  params = { { key = "level", type = "number", default = 0.5, min = 0, max = 1 } },
}
function warm.pixel()
  return 1, 0.5, 0.25
end

local cool = { id = "cool", name = "Cool", kinds = { "strip", "bulb" } }
function cool.pixel()
  return { 0.1, 0.4, 0.9 }
end

local spin = { id = "spin", name = "Spin" }
function spin.frame()
  while true do
  end
end
function spin.pixel()
  return nil
end

local crash = { id = "crash", name = "Crash" }
function crash.pixel()
  error("crash", 0)
end

local refuse = { id = "refuse", name = "Refuse" }
function refuse.create()
  error("no", 0)
end
function refuse.pixel()
  return nil
end

local kicks = { id = "kicks", name = "Kicks" }
function kicks.create()
  return { red = 0 }
end
function kicks.frame(state)
  state.red = #events("kick", -1e9, 1e9) / 10
  return 1
end
function kicks.pixel(state)
  return state.red, 0, 0
end

return {
  id = "test",
  name = "Test effects",
  version = "1.0.0",
  effects = { warm, cool, spin, crash, refuse, kicks },
}
