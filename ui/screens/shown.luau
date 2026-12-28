-- Tells the app that something shows, for what it reads only meanwhile. The
-- same thing may show in several places: the app hears of the first to come
-- and the last to go.

local B = require("../bridge")

local counts: { [string]: number } = {}

-- Says `name` is shown, and gives what says it is gone.
return function(name: string): () -> ()
	counts[name] = (counts[name] or 0) + 1
	if counts[name] == 1 then
		B.send(name, { on = true })
	end
	local gone = false
	return function()
		if gone then
			return
		end
		gone = true
		counts[name] -= 1
		if counts[name] == 0 then
			B.send(name, { on = false })
		end
	end
end
