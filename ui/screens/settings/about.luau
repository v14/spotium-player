-- About: what this is, and whose work it stands on.

local B = require("../../bridge")
local Icon = require("../../ds/icon")
local item = require("./item")

-- The MIT licence, as both notices have it (licenses/).
local MIT = {
	"Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:",
	"The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.",
	"THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.",
}

local WORKS = {
	{ id = "spotifast", name = "Spotifast", notice = "Copyright (c) 2026 Carmine Paolino", text = "Spotium’s engine is built on Spotifast, a small native Spotify client." },
	{ id = "zeron", name = "Zeron", notice = "Copyright (c) 2026 Wing", text = "Themes and ideas of its interface." },
}

local Notice = ui.component(function(props: { id: string, name: string, notice: string }): Node
	local open: State<boolean> = ui.use_state(false)
	local function toggle()
		open:set(not open:peek())
	end
	return ui.column {
		w_full = true,
		gap = 10,
		ui.row {
			id = `license-{props.id}`,
			role = "button",
			label = `{props.name}: MIT License`,
			expanded = open,
			focusable = true,
			focus_on_press = false,
			gap = 5,
			items = "center",
			self = "start",
			color = "$text.secondary",
			hover = { color = "$text.primary" },
			on_click = toggle,
			on_key = function(e)
				if e.key == "Enter" or e.key == " " then
					toggle()
					return true
				end
				return nil
			end,
			ui.text { "MIT License", text_size = "$type.12.5", weight = 500 },
			Icon {
				function()
					return if open:get() then "chevron-down" else "chevron"
				end,
				size = 13,
			},
		},
		ui.show(open, function()
			local text: any = { id = `license-{props.id}-text`, w_full = true, gap = 9 }
			local function line(words: string): Node
				return ui.text {
					words,
					literal = true,
					w_full = true,
					wrap = true,
					align = "left",
					selectable = true,
					text_size = "$type.12",
					line_height = "$line.17",
					color = "$text.secondary",
				}
			end
			text[1] = line(props.notice)
			for _, words in MIT do
				table.insert(text, line(words))
			end
			return ui.column(text)
		end),
	}
end)

local works: { item.Row } = {}
for i, work in WORKS do
	works[i] = {
		title = work.name,
		text = work.text,
		words = "license licence mit copyright open source",
		below = function()
			return Notice { id = work.id, name = work.name, notice = work.notice }
		end,
	}
end

return {
	id = "about",
	title = "About",
	icon = "info",
	sections = {
		{
			rows = {
				{
					title = "Spotium",
					words = "version about",
					text = function()
						local version = B.version:get()
						return `{if version then `Version {version}. ` else ""}A small Spotify player for the Mac. It is not made by Spotify.`
					end,
				},
			},
		},
		{ title = "With thanks to", rows = works },
	},
} :: item.Page
