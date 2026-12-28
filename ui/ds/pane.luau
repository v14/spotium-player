-- What everything that floats is drawn on: menus, the lists of a choice and
-- the panes over the player bar. They stand in windows of their own on the
-- Mac, with the system's blur behind them, and there `ui.glass` shows
-- nothing. So the pane has the theme's own colour, a little see-through, and
-- never waits for the system to colour it.

local M = {}

M.RADIUS = 14

-- For the panel zgx opens. `with` is what else it is given.
function M.look(with: { [any]: any }): any
	local out: { [any]: any } = {
		bg = "$app.pane",
		p = 0,
		border = 1,
		border_color = "$border",
		rounded = M.RADIUS,
		shadow = "$shadow.lg",
	}
	for name, value in with do
		out[name] = value
	end
	return out
end

return M
