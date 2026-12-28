-- The demo with a way to open any of its places, for the tests: `go-to`
-- takes an address.

local host = require("./demo/host")
local nav = require("./screens/nav")

host.start("home")

local to = ui.state("go-to", "")
ui.effect(function()
	if to:get() ~= "" then
		nav.open(to:peek())
	end
end)

return require("./app")
