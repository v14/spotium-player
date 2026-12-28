-- The window with invented songs, for trying the interface without the app:
--
--     zgx run demo.luau
--     zgx run demo.luau signed_out  from the sign-in screen
--     zgx run demo.luau everything  with the 10,000 songs open

local host = require("./demo/host")
host.start(ui.args[1])

return require("./app")
