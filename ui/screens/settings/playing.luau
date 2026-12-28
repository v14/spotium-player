-- Playing: what comes after the last song, podcasts, and the Spotify app.

local B = require("../../bridge")
local Bar = require("../../ds/bar")
local Spinner = require("../../ds/spinner")
local Switch = require("../../ds/switch")
local item = require("./item")
local state = require("./state")

local function switch(id: string, label: string, name: string): () -> Node
	return function()
		return Switch {
			id = id,
			label = label,
			on = function()
				return (state.get() :: any)[name]
			end,
			set = function(on)
				state.set(name, on)
			end,
		}
	end
end

return {
	id = "playing",
	title = "Playing",
	icon = "play-circle",
	there = state.have,
	sections = {
		{
			title = "Songs",
			rows = {
				{ title = "Autoplay", text = "Similar songs go on after the last one.", words = "continue radio similar", control = switch("autoplay", "Autoplay", "autoplay") },
				{
					title = "Fewer repeats",
					text = "Shuffle keeps songs you heard lately for last.",
					words = "shuffle random",
					control = switch("fewer-repeats", "Fewer repeats", "fewer_repeats"),
				},
			},
		},
		{
			title = "Podcasts",
			rows = {
				{
					title = "Speed",
					text = "How fast episodes play.",
					words = "podcast episode faster slower",
					control = function()
						return Bar {
							id = "speed",
							label = "Podcast speed",
							min = 0.5,
							max = 3.5,
							step = 0.1,
							home = 1,
							value = function()
								return state.get().speed
							end,
							set = function(speed)
								state.set("speed", speed)
							end,
							text = function(speed)
								return `{math.round(speed * 10) / 10}×`
							end,
							disabled = state.elsewhere,
						}
					end,
				},
			},
		},
		{
			title = "Spotify app",
			hidden = function()
				return B.spotify_app:get() == nil
			end,
			rows = {
				{
					title = "Play through the Spotify app",
					text = function()
						local app = B.spotify_app:get()
						if app and not app.installed then
							return "Spotify is not installed on this Mac."
						end
						return "For lossless sound and audiobooks. Spotify plays in the background and Spotium stays the remote. The equalizer, crossfade, speed and Sing Along do nothing meanwhile."
					end,
					words = "lossless hifi audiobook connect",
					control = function()
						return ui.row {
							gap = 10,
							items = "center",
							color = "$text.secondary",
							ui.show(function()
								local app = B.spotify_app:get()
								return app ~= nil and app.status == "starting"
							end, function()
								return Spinner { size = 16, label = "Starting Spotify" }
							end),
							Switch {
								id = "spotify-app",
								label = "Play through the Spotify app",
								on = function()
									local app = B.spotify_app:get()
									return app ~= nil and app.on
								end,
								disabled = function()
									local app = B.spotify_app:get()
									return app == nil or not (app.installed or app.on)
								end,
								set = function(on)
									B.send("spotify_app", { on = on })
								end,
							},
						}
					end,
				},
			},
		},
	},
} :: item.Page
