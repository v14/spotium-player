-- Network: going through a proxy.

local B = require("../../bridge")
local Button = require("../../ds/button")
local Select = require("../../ds/select")
local Spinner = require("../../ds/spinner")
local item = require("./item")
local state = require("./state")

local MODES: { Select.Option } = {
	{ id = "off", label = "None" },
	{ id = "system", label = "The Mac’s own" },
	{ id = "http", label = "HTTP" },
	{ id = "socks", label = "SOCKS5" },
}

-- What is chosen but not saved yet: "" is nothing.
local mode = ui.state("proxy-mode", "")

local function proxy(): B.Proxy
	return state.get().proxy
end

local function chosen(): string
	local now = mode:get()
	return if now ~= "" then now else proxy().mode
end

local function by_hand(): boolean
	local now = chosen()
	return now == "http" or now == "socks"
end

local function field(props: { id: string, label: string, value: State<string>, w: number?, placeholder: any?, secure: boolean?, on_submit: () -> () }): Node
	local input: any = {
		id = props.id,
		label = props.label,
		value = props.value,
		placeholder = props.placeholder,
		secure = props.secure,
		w_full = true,
		h = 36,
		px = 11,
		rounded = 9,
		bg = "$app.field",
		border = 1,
		border_color = "$border",
		text_size = "$type.13",
		spellcheck = false,
		autocorrect = false,
		on_submit = props.on_submit,
	}
	return ui.column {
		grow = if props.w then 0 else 1,
		basis = props.w or 0,
		min_w = 0,
		gap = 6,
		ui.text { props.label, align = "left", text_size = "$type.12", weight = 600, color = "$text.secondary" },
		ui.input(input),
	}
end

local Form = ui.component(function(): Node
	local was = proxy()
	local host, port = ui.use_state(was.host), ui.use_state(was.port)
	local username, password = ui.use_state(was.username), ui.use_state("")
	-- The saved password never comes back here, so one that is not typed
	-- anew is left as it is.
	local typed = ui.use_state(false)
	ui.effect(function()
		if password:get() ~= "" then
			typed:set(true)
		end
	end)
	local function whole(): boolean
		local number = tonumber(port:get())
		return host:get():find("%S") ~= nil and number ~= nil and number >= 1 and number <= 65535 and number % 1 == 0
	end
	local function save()
		if not whole() then
			return
		end
		B.send("proxy", {
			mode = chosen(),
			host = (host:peek():gsub("%s", "")),
			port = (port:peek():gsub("%s", "")),
			username = username:peek(),
			password = if typed:peek() then password:peek() else nil,
		})
		mode:set("")
		typed:set(false)
		password:set("")
	end
	return ui.column {
		w_full = true,
		gap = 12,
		ui.row {
			w_full = true,
			gap = 12,
			field { id = "proxy-host", label = "Address", value = host, placeholder = "proxy.example.com", on_submit = save },
			field { id = "proxy-port", label = "Port", value = port, w = 96, placeholder = "8080", on_submit = save },
		},
		ui.row {
			w_full = true,
			gap = 12,
			field { id = "proxy-username", label = "Name, if it wants one", value = username, on_submit = save },
			field {
				id = "proxy-password",
				label = "Password",
				value = password,
				secure = true,
				placeholder = function()
					return if proxy().has_password and not typed:get() then "Saved" else ""
				end,
				on_submit = save,
			},
		},
		ui.row {
			w_full = true,
			gap = 8,
			justify = "end",
			ui.show(function()
				return proxy().has_password and proxy().mode == chosen()
			end, function()
				return Button {
					id = "proxy-forget",
					label = "Forget the password",
					on_click = function()
						local now = proxy()
						B.send("proxy", { mode = now.mode, host = now.host, port = now.port, username = now.username, password = "" })
					end,
				}
			end),
			Button {
				id = "proxy-save",
				label = "Save",
				tone = "primary",
				disabled = function()
					return not whole()
				end,
				on_click = save,
			},
		},
	}
end)

return {
	id = "network",
	title = "Network",
	icon = "network",
	there = state.have,
	sections = {
		{
			title = "Proxy",
			rows = {
				{
					title = "Go through a proxy",
					text = "For networks that let nothing else out. Spotium connects again when it changes.",
					words = "proxy http socks socks5 server password vpn firewall",
					problem = function()
						return proxy().problem
					end,
					control = function()
						return ui.row {
							gap = 10,
							items = "center",
							color = "$text.secondary",
							ui.show(function()
								return proxy().applying
							end, function()
								return Spinner { size = 16, label = "Connecting" }
							end),
							Select {
								id = "proxy-mode",
								label = "Proxy",
								w = 150,
								options = function()
									return MODES
								end,
								value = chosen,
								pick = function(id)
									local to = tostring(id)
									if to == "off" or to == "system" then
										mode:set("")
										B.send("proxy", { mode = to })
									else
										mode:set(to)
									end
								end,
							},
						}
					end,
					below = function()
						return ui.show(by_hand, function()
							return Form {}
						end)
					end,
				},
			},
		},
	},
} :: item.Page
