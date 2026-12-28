-- Storage: the songs kept on this Mac, and the listener's own files.

local B = require("../../bridge")
local Button = require("../../ds/button")
local Select = require("../../ds/select")
local Switch = require("../../ds/switch")
local ask = require("./ask")
local item = require("./item")
local state = require("./state")

local LIMITS: { Select.Option } = {}
for i, mb in { 512, 1024, 2048, 4096, 8192, 16384 } do
	LIMITS[i] = { id = mb, label = if mb < 1024 then `{mb} MB` else `{mb // 1024} GB` }
end

local function size(bytes: number): string
	if bytes < 1e6 then
		return if bytes < 1000 then "Nothing" else `{math.ceil(bytes / 1000)} KB`
	elseif bytes < 1e9 then
		return `{math.round(bytes / 1e6)} MB`
	end
	return `{math.round(bytes / 1e8) / 10} GB`
end

return {
	id = "storage",
	title = "Storage",
	icon = "storage",
	there = state.have,
	sections = {
		{
			title = "Songs you played",
			rows = {
				{
					title = "Keep played songs",
					text = "A song you hear again does not have to load. Changing this stops the music for a moment.",
					words = "cache disk space download",
					control = function()
						return Switch {
							id = "cache",
							label = "Keep played songs",
							on = function()
								return state.get().cache
							end,
							set = function(on)
								state.set("cache", on)
							end,
						}
					end,
				},
				{
					title = "At most",
					text = "The oldest songs make room for new ones.",
					words = "cache limit disk space size",
					hidden = function()
						return not state.get().cache
					end,
					control = function()
						return Select {
							id = "cache-limit",
							label = "Room for played songs",
							w = 110,
							options = function()
								return LIMITS
							end,
							value = function()
								return state.get().cache_limit_mb
							end,
							pick = function(mb)
								state.set("cache_limit_mb", mb)
							end,
						}
					end,
				},
				{
					title = "Used now",
					words = "cache clear empty delete disk space",
					text = function()
						local now = state.get()
						return if now.cache_clearing then "Clearing…" elseif now.cache_used then size(now.cache_used) else "Counting…"
					end,
					control = function()
						return Button {
							id = "cache-clear",
							label = "Clear",
							disabled = function()
								local now = state.get()
								return now.cache_clearing or (now.cache_used or 0) == 0
							end,
							on_click = function()
								ask.sure("Clear the played songs?", "They load again when you play them. Nothing in your library changes.", "Clear", function()
									B.send("cache_clear")
								end)
							end,
						}
					end,
				},
			},
		},
		{
			title = "Your own files",
			rows = {
				{
					title = "Local files",
					text = function()
						return state.get().local_files or "Music from a folder on this Mac, in Your Library under Local Files."
					end,
					words = "folder mp3 own music",
					control = function()
						return ui.row {
							gap = 8,
							shrink = 0,
							ui.show(function()
								return state.get().local_files ~= nil
							end, function()
								return Button {
									id = "local-files-forget",
									label = "Forget",
									on_click = function()
										B.send("local_files", { on = false })
									end,
								}
							end),
							Button {
								id = "local-files",
								label = "Choose folder…",
								on_click = function()
									B.send("local_files", { on = true })
								end,
							},
						}
					end,
				},
			},
		},
	},
} :: item.Page
