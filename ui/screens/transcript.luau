-- An episode's words, read on its page once one asks for them. A line that
-- knows its time plays the episode from there.

local B = require("../bridge")
local Button = require("../ds/button")
local Icon = require("../ds/icon")
local Note = require("../ds/note")
local format = require("../format")
local press = require("./press")
local skeleton = require("../ds/skeleton")

type Line = { ms: number?, text: string, heading: boolean? }

local STEP = 60

return ui.component(function(props: { uri: string }): Node
	local uri = props.uri
	local on = ui.use_state(false)
	local many = ui.use_state(STEP)
	ui.on_cleanup(function()
		if on:peek() then
			B.send("transcript_shown", { uri = uri, on = false })
		end
	end)
	local function mine(): B.Transcript?
		local words = B.transcript:get()
		return if words and words.uri == uri then words else nil
	end
	local lines = ui.computed(function(): { { index: number, line: Line } }
		local words = mine()
		local out = {}
		for i, line in if words then words.lines else {} do
			if i > many:get() then
				break
			end
			out[i] = { index = i, line = line }
		end
		return out
	end)
	local function toggle()
		on:set(not on:peek())
		B.send("transcript_shown", { uri = uri, on = on:peek() })
	end
	return ui.column {
		w_full = true,
		px = 24,
		gap = 12,
		ui.row {
			Button {
				id = "transcript-toggle",
				label = "Transcript",
				icon = Icon { "lyrics", size = 16 },
				on_click = toggle,
			},
		},
		ui.show(on, function()
			return ui.switch(function()
				local words = mine()
				return if words then words.status else "loading"
			end, {
				loading = function()
					local bones: any = { w_full = true, gap = 14, pt = 6, opacity = skeleton.breath() }
					for i = 1, 6 do
						bones[i] = skeleton.bar { w = `{ ({ 62, 70, 48, 66, 58, 40 })[i] }%`, h = 13 }
					end
					return ui.column(bones)
				end,
				none = function()
					return Note { id = "transcript-none", icon = "lyrics", title = "This episode has no transcript", small = true }
				end,
				ready = function()
					return ui.column {
						id = "transcript",
						w_full = true,
						ui.each(lines, function(it: { index: number, line: Line })
							local line = it.line
							if line.heading then
								return ui.text {
									line.text,
									literal = true,
									heading = 3,
									wrap = true,
									w_full = true,
									max_w = 760,
									align = "left",
									pt = 16,
									pb = 4,
									text_size = "$type.15",
									line_height = "$line.21",
									weight = 700,
								}
							end
							local ms = line.ms
							local function go()
								if ms then
									B.send("episode_play", { uri = uri, ms = ms })
								end
							end
							return ui.row {
								w_full = true,
								max_w = 840,
								mx = -10,
								px = 10,
								py = 5,
								gap = 14,
								items = "start",
								rounded = 8,
								role = if ms then "button" else nil,
								label = if ms then `Play from {format.clock(ms)}: {line.text}` else nil,
								focusable = ms ~= nil,
								focus_on_press = false,
								hover = if ms then { bg = "$hover" } else nil,
								on_click = if ms then go else nil,
								on_key = if ms then press(go) else nil,
								if ms
									then ui.text {
										format.clock(ms),
										w = 48,
										shrink = 0,
										tabular = true,
										align = "left",
										text_size = "$type.12.5",
										line_height = "$line.22",
										color = "$text.tertiary",
									}
									else nil,
								ui.text { line.text, literal = true, wrap = true, grow = 1, basis = 0, min_w = 0, align = "left", text_size = "$type.14", line_height = "$line.22" },
							}
						end, {
							w_full = true,
							key = function(it: { index: number, line: Line })
								return it.index
							end,
						}),
						ui.show(function()
							local words = mine()
							return words ~= nil and #words.lines > many:get()
						end, function()
							return ui.row {
								pt = 10,
								Button {
									id = "transcript-more",
									label = "Show more",
									on_click = function()
										many:set(many:peek() + STEP * 2)
									end,
								},
							}
						end),
					}
				end,
			} :: any)
		end),
	}
end)
