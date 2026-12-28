-- Sound: how good, how loud, where it comes out, and the equalizer.

local B = require("../../bridge")
local Bar = require("../../ds/bar")
local Button = require("../../ds/button")
local Choice = require("../../ds/choice")
local Fader = require("../../ds/fader")
local Select = require("../../ds/select")
local Switch = require("../../ds/switch")
local ask = require("./ask")
local item = require("./item")
local state = require("./state")

local MOMENT = "Changing this stops the music for a moment."

local function switch(id: string, label: string, name: string, disabled: (() -> boolean)?): () -> Node
	return function()
		return Switch {
			id = id,
			label = label,
			disabled = disabled,
			on = function()
				return (state.get() :: any)[name]
			end,
			set = function(on)
				state.set(name, on)
			end,
		}
	end
end

-- The equalizer --------------------------------------------------------------

local function eq(): B.Equalizer
	return state.get().equalizer
end

local function mine(): boolean
	local now = eq()
	return now.preset ~= nil and table.find(now.own, now.preset) ~= nil
end

-- Its sliders do nothing while it is off.
local function idle(): boolean
	return state.elsewhere() or not eq().on
end

local function hertz(hz: number): string
	return if hz >= 1000 then `{math.round(hz / 100) / 10}k` else tostring(math.round(hz))
end

local function signed(db: number): string
	return if db > 0 then `+{db} dB` else `{db} dB`
end

local function presets(): Node
	return ui.row {
		gap = 8,
		shrink = 0,
		items = "center",
		ui.show(mine, function()
			return Button {
				id = "equalizer-delete",
				label = "Delete",
				on_click = function()
					local name = eq().preset
					if name then
						ask.sure(`Delete “{name}”?`, "The sliders stay as they are.", "Delete", function()
							B.send("equalizer_delete", { name = name })
						end)
					end
				end,
			}
		end),
		ui.show(function()
			return eq().preset == nil
		end, function()
			return Button {
				id = "equalizer-save",
				label = "Save as…",
				disabled = idle,
				on_click = function()
					ask.name("Save these sliders", "", "Save", function(name)
						B.send("equalizer_save", { name = name })
					end)
				end,
			}
		end),
		Select {
			id = "equalizer-preset",
			label = "Preset",
			w = 170,
			disabled = idle,
			options = function()
				local now = eq()
				local out: { Select.Option } = {}
				for _, name in now.presets do
					table.insert(out, { id = name, label = name, group = if table.find(now.own, name) then "Yours" else "Built in" })
				end
				return out
			end,
			value = function()
				return eq().preset or ""
			end,
			shown = function()
				return eq().preset or "Custom"
			end,
			pick = function(name)
				B.send("equalizer", { preset = name })
			end,
		},
	}
end

local function faders(): Node
	local row: any = {
		id = "equalizer-bands",
		w_full = true,
		gap = 2,
		items = "end",
		opacity = function()
			return if idle() then 0.45 else 1
		end,
	}
	for band, at in eq().bands do
		row[band] = Fader {
			id = `equalizer-{band}`,
			label = `{hertz(at.hz)} hertz`,
			text = hertz(at.hz),
			most = 12,
			step = 0.5,
			disabled = idle,
			value = function()
				local now = eq().bands[band]
				return if now then now.db else 0
			end,
			set = function(db)
				B.send("equalizer", { band = band, db = db })
			end,
		}
	end
	return ui.row(row)
end

return {
	id = "sound",
	title = "Sound",
	icon = "sliders",
	there = state.have,
	sections = {
		{
			title = "Quality",
			rows = {
				{
					title = "Streaming quality",
					text = function()
						local rate = ({ low = "96", normal = "160", high = "320" } :: any)[state.get().quality] or "320"
						return `About {rate} kbps. {MOMENT}`
					end,
					words = "bitrate kbps high low",
					control = function()
						return Choice {
							id = "quality",
							label = "Streaming quality",
							options = { { id = "low", label = "Low" }, { id = "normal", label = "Normal" }, { id = "high", label = "High" } },
							value = function()
								return state.get().quality
							end,
							pick = function(quality)
								state.set("quality", quality)
							end,
						}
					end,
				},
				{
					title = "Same loudness for every song",
					text = `Quiet and loud recordings are brought together. {MOMENT}`,
					words = "normalise normalize volume level",
					control = switch("normalise", "Same loudness for every song", "normalise"),
				},
			},
		},
		{
			title = "Output",
			rows = {
				{
					title = "Play on",
					text = MOMENT,
					words = "output device speakers headphones",
					control = function()
						return Select {
							id = "output",
							label = "Play on",
							w = 220,
							options = function()
								local out: { Select.Option } = { { id = "", label = "The Mac’s output" } }
								for _, device in state.get().outputs or {} do
									table.insert(out, { id = device.id, label = device.name })
								end
								return out
							end,
							shown = function()
								local now = state.get()
								if now.output == "" then
									return "The Mac’s output"
								end
								for _, device in now.outputs or {} do
									if device.id == now.output then
										return device.name
									end
								end
								return if now.outputs then "Not connected" else "Looking…"
							end,
							value = function()
								return state.get().output
							end,
							pick = function(id)
								state.set("output", id)
							end,
						}
					end,
				},
				{
					title = "Mono",
					text = "Both ears hear the same.",
					words = "stereo accessibility",
					control = switch("mono", "Mono", "mono"),
				},
				{
					title = "Balance",
					words = "left right pan ear",
					control = function()
						return Bar {
							id = "balance",
							label = "Balance",
							min = -1,
							max = 1,
							step = 0.05,
							home = 0,
							text_w = 64,
							value = function()
								return state.get().balance
							end,
							set = function(balance)
								state.set("balance", balance)
							end,
							text = function(balance)
								local part = math.round(math.abs(balance) * 100)
								return if part == 0 then "Middle" elseif balance < 0 then `{part}% left` else `{part}% right`
							end,
						}
					end,
				},
			},
		},
		{
			title = "Between songs",
			rows = {
				{
					title = "Crossfade",
					text = "Songs overlap. Albums played in order stay without a gap.",
					words = "fade gapless overlap",
					control = function()
						return Bar {
							id = "crossfade",
							label = "Crossfade",
							min = 0,
							max = 12,
							step = 1,
							home = 0,
							disabled = state.elsewhere,
							value = function()
								return state.get().crossfade
							end,
							set = function(seconds)
								state.set("crossfade", seconds)
							end,
							text = function(seconds)
								return if seconds == 0 then "Off" else `{math.round(seconds)} s`
							end,
						}
					end,
				},
				{
					title = "On the beat",
					text = "The overlap lines up with the beat of both songs.",
					words = "mix automix dj crossfade",
					control = switch("mix", "On the beat", "mix", function()
						return state.elsewhere() or state.get().crossfade == 0
					end),
				},
			},
		},
		{
			title = "Equalizer",
			id = "settings-equalizer",
			rows = {
				{
					title = "Equalizer",
					text = function()
						return if state.elsewhere() then "It does nothing while another player makes the sound." else nil
					end,
					words = "eq bass treble bands sound",
					control = function()
						return Switch {
							id = "equalizer",
							label = "Equalizer",
							disabled = state.elsewhere,
							on = function()
								return eq().on
							end,
							set = function(on)
								B.send("equalizer", { on = on })
							end,
						}
					end,
				},
				{ title = "Preset", words = "eq equalizer bass treble rock pop save", control = presets, below = faders },
				{
					title = "Loudness before it",
					text = "Turn it down if raised bands crackle.",
					words = "eq equalizer preamp gain clipping",
					control = function()
						return Bar {
							id = "preamp",
							label = "Loudness before the equalizer",
							min = -12,
							max = 12,
							step = 0.5,
							home = 0,
							text_w = 60,
							disabled = idle,
							value = function()
								return eq().preamp
							end,
							set = function(db)
								B.send("equalizer", { preamp = db })
							end,
							text = signed,
						}
					end,
				},
			},
		},
		{
			title = "Sing Along",
			rows = {
				{
					title = "Sing Along",
					text = "Turns the voice down. It is approximate: some songs keep a little of it, and some instruments go quieter too. Off again when Spotium starts.",
					words = "karaoke vocals voice",
					control = switch("sing-along", "Sing Along", "sing_along", state.elsewhere),
				},
			},
		},
	},
} :: item.Page
