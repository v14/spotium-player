-- A song's heart: a press likes it or takes that back, and a right click, or
-- the Menu key, asks which playlists it goes into.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local picker = require("./picker")

export type Props = {
	uri: () -> string?,
	liked: () -> boolean,
	id: string?,
	size: number?,
	glyph: number?,
	invisible: (() -> boolean)?,
	tooltip: boolean?,
	focusable: boolean?,
}

return function(props: Props): Node
	return IconButton {
		id = props.id,
		icon = function()
			return if props.liked() then "heart-solid" else "heart"
		end,
		label = function()
			return if props.liked() then "Remove from Liked Songs" else "Add to Liked Songs"
		end,
		pressed = props.liked,
		color = function()
			return if props.liked() then "$app.heart" else "$text.secondary"
		end,
		size = props.size or 32,
		glyph = props.glyph or 17,
		-- A file of the listener's own cannot be liked.
		invisible = function()
			local uri = props.uri()
			return (uri ~= nil and uri:find("^spotify:local:") ~= nil) or (props.invisible ~= nil and props.invisible())
		end,
		tooltip = props.tooltip,
		focusable = props.focusable,
		on_click = function()
			local uri = props.uri()
			if uri then
				B.send("like", { uri = uri, on = not props.liked() })
			end
		end,
		on_menu = function()
			local uri = props.uri()
			if uri then
				picker.open { uris = { uri } }
			end
		end,
	}
end
