-- The real interface with its actions written down in place of sent, for the
-- tests: `app:state("sent")` lists them, and the shared state is theirs to set.

local B = require("./bridge")

local sent = ui.state("sent", {} :: { any })

B.answer_with(function(name, arg)
	sent:push({ name = name, arg = arg })
end)

return require("./app")
