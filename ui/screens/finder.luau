-- A field with a list under it, worked from the field: the arrows move
-- through the list, Enter chooses, and the pointer does both too. The
-- palette and the list of playlists are made of it.

local Icon = require("../ds/icon")
local Menu = require("../ds/menu")
local scrollbar = require("../ds/scrollbar")

local M = {}

-- What a row needs to be found by; the rest is its own.
export type Item = { id: string, label: string, [string]: any }

export type Props = {
	id: string,
	-- What the field asks for.
	label: string,
	text: State<string>,
	items: State<{ any }>,
	height: number,
	-- How many rows show before the list scrolls.
	most: number,
	-- What stands over and under the two, so that they fit a low window.
	around: number?,
	row: (item: any, live: State<any>) -> Node,
	choose: (item: any, held: { cmd: boolean? }) -> (),
	-- A tick a row carries, for assistive technology.
	checked: ((item: any) -> boolean)?,
	none: () -> string,
}

function M.view(props: Props): { Node }
	local items = props.items
	local at = ui.use_state(1)
	local list: any = ui.ref()
	ui.effect(function()
		local _ = props.text:get()
		at:set(1)
		local node = list:peek()
		if node then
			node:scroll_to_row(1, { align = "nearest" })
		end
	end)
	local function active(): number
		return math.min(at:get(), math.max(items:len(), 1))
	end
	local function name(item: any): string
		return `{props.id}-{item.id}`
	end
	local function move(to: number)
		local n = items:len()
		if n == 0 then
			return
		end
		at:set(math.clamp(to, 1, n))
		local node = list:peek()
		if node then
			node:scroll_to_row(at:peek(), { align = "nearest" })
		end
	end
	return {
		ui.row {
			w_full = true,
			h = 52,
			px = 18,
			gap = 12,
			shrink = 0,
			items = "center",
			Icon { "search", size = 18, color = "$text.secondary" },
			ui.input({
				id = `{props.id}-field`,
				label = props.label,
				placeholder = props.label,
				inputmode = "search",
				value = props.text,
				autofocus = true,
				grow = 1,
				basis = 0,
				min_w = 0,
				h = 32,
				p = 0,
				border = 0,
				bg = "transparent",
				text_size = "$type.16",
				focus = { border = 0, shadow = false, outline = 0 },
				active_descendant = function()
					local item = items:at(active())
					return if item then name(item) else nil
				end,
				on_key = function(e: any): boolean?
					local now = active()
					if e.key == "ArrowDown" then
						move(if now >= items:len() then 1 else now + 1)
					elseif e.key == "ArrowUp" then
						move(if now <= 1 then items:len() else now - 1)
					elseif e.key == "PageDown" then
						move(now + props.most)
					elseif e.key == "PageUp" then
						move(now - props.most)
					elseif e.key == "Enter" then
						local item = items:at(now)
						if item then
							props.choose(item, { cmd = e.cmd })
						end
					else
						return nil
					end
					return true
				end,
			} :: any),
		},
		ui.div { w_full = true, h = 1, shrink = 0, bg = "$border.subtle" },
		ui.show(function()
			return items:len() == 0
		end, function()
			return ui.text {
				props.none,
				literal = true,
				w_full = true,
				h = props.height * 2,
				line_height = props.height * 2,
				align = "center",
				text_size = "$type.13.5",
				truncate = true,
				px = 20,
				color = "$text.secondary",
			}
		end),
		ui.list {
			id = `{props.id}-list`,
			ref = list,
			role = "listbox",
			label = props.label,
			w_full = true,
			h = function()
				local all = math.min(items:len(), props.most) * props.height + (if items:len() > 0 then 12 else 0)
				return math.min(all, Menu.room(all, 53 + (props.around or 0)))
			end,
			px = 6,
			py = 6,
			data = items,
			key = "id",
			height = props.height,
			scrollbar = scrollbar(),
			overscroll = "contain",
			row = function(item: any, _index, live): Node
				local function on(): boolean
					local now = items:at(active())
					return now ~= nil and now.id == item.id
				end
				return ui.row {
					id = name(item),
					role = "option",
					label = item.label,
					selected = on,
					checked = (if props.checked
						then function(): boolean
							return (props.checked :: any)(item)
						end
						else nil) :: any,
					focus_on_press = false,
					w_full = true,
					h = props.height,
					px = 10,
					gap = 12,
					items = "center",
					rounded = 8,
					bg = function()
						return if on() then "$app.selected" else "transparent"
					end,
					on_pointer_move = function(e)
						-- The list moving under a pointer at rest is no choice.
						if (e.dx ~= 0 or e.dy ~= 0) and not on() then
							local i = items:index_of("id", item.id)
							if i then
								at:set(i)
							end
						end
					end,
					on_click = function(e)
						props.choose(live:peek(), { cmd = e.cmd })
					end,
					props.row(item, live :: any),
				}
			end,
		},
	}
end

return M
