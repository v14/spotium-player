-- Before the library: signing in with the listener's own Spotify app, and
-- the moments of connecting and failing.

local B = require("../bridge")
local Button = require("../ds/button")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Spinner = require("../ds/spinner")
local motion = require("../ds/motion")

local DASHBOARD = "https://developer.spotify.com/dashboard"
local REDIRECT = "http://127.0.0.1:8989/login"
local WIDTH = 400

-- The Client ID in what was typed or pasted: 32 of 0-9 and a-f.
local function id_in(text: string): string?
	local id = text:gsub("%s", ""):lower()
	return if #id == 32 and id:match("^%x+$") then id else nil
end

local function title(text: string): Node
	return ui.text { text, heading = 1, text_size = "$type.24", line_height = "$line.30", weight = 700, letter_spacing = -0.3, align = "center" }
end

local function body(text: string | () -> string, id: string?): Node
	return ui.text {
		text,
		id = id,
		live = "polite",
		literal = true,
		max_w = WIDTH,
		text_size = "$type.14",
		line_height = "$line.20",
		color = "$text.secondary",
		align = "center",
		wrap = "balance",
	}
end

local function mark(): Node
	return ui.row {
		w = 60,
		h = 60,
		mb = 8,
		items = "center",
		justify = "center",
		rounded = 17,
		bg = "$app.quiet",
		Icon { "mark", size = 34, color = "$accent" },
	}
end

local function step(n: number, content: Node, after: Node?): Node
	return ui.row {
		w_full = true,
		gap = 12,
		items = "start",
		ui.row {
			w = 22,
			h = 22,
			shrink = 0,
			items = "center",
			justify = "center",
			rounded = 11,
			bg = "$app.quiet",
			ui.text { tostring(n), text_size = "$type.11", weight = 600, tabular = true, color = "$text.secondary" },
		},
		ui.column { grow = 1, basis = 0, min_w = 0, gap = 7, pt = 1, content, after },
	}
end

local function line(children: { any }): Node
	local text: any = { w_full = true, text_size = "$type.13", line_height = "$line.20", color = "$text.secondary" }
	for i, child in children do
		text[i] = child
	end
	return ui.rich(text)
end

local Redirect = ui.component(function(): Node
	local copied = ui.use_state(false)
	return ui.row {
		h = 32,
		pl = 11,
		pr = 3,
		gap = 6,
		items = "center",
		rounded = 8,
		bg = "$app.field",
		ui.text { REDIRECT, id = "redirect", literal = true, font = "mono", text_size = "$type.12", grow = 1, basis = 0, truncate = true, selectable = true },
		IconButton {
			id = "copy-redirect",
			icon = function()
				return if copied:get() then "check" else "copy"
			end,
			label = function()
				return if copied:get() then "Copied" else "Copy the redirect address"
			end,
			size = 26,
			glyph = 14,
			on_click = function()
				ui.clipboard.write(REDIRECT)
				copied:set(true)
				ui.after(1600, function()
					copied:set(false)
				end)
			end,
		},
	}
end)

local Form = ui.component(function(): Node
	local text = ui.use_state(B.session:peek().client_id or "")
	-- What the app last said is wrong; typing takes the mark away.
	local wrong = ui.use_state(B.session:peek().problem == "client_id")
	ui.effect(function()
		wrong:set(B.session:get().problem == "client_id")
	end)
	local ready = ui.computed(function(): boolean
		return id_in(text:get()) ~= nil
	end)
	local function go()
		local id = id_in(text:peek())
		if id then
			B.send("sign_in", { client_id = id })
		end
	end
	local over = ui.use_state(false)
	return ui.column {
		w_full = true,
		max_w = WIDTH,
		gap = 22,
		items = "center",
		ui.column {
			items = "center",
			gap = 8,
			mark(),
			title("Sign in to Spotify"),
			body("Spotify asks you to use your own free app for this. You set it up once, and it takes about two minutes."),
		},
		ui.column {
			w_full = true,
			gap = 14,
			step(
				1,
				line {
					"Open the ",
					ui.span { "Spotify developer dashboard", href = DASHBOARD, color = "$accent" },
					" and create an app.",
				}
			),
			step(2, line { "Tick “Web API” and add this redirect address:" }, Redirect {}),
			step(3, line { "Copy the app’s Client ID and paste it here." }),
		},
		ui.column {
			w_full = true,
			gap = 8,
			ui.input {
				id = "client-id",
				label = "Client ID",
				placeholder = "Client ID",
				value = function()
					return text:get()
				end,
				on_change = function(typed)
					text:set(typed)
					wrong:set(false)
				end,
				on_submit = go,
				spellcheck = false,
				autocorrect = false,
				w_full = true,
				h = 40,
				px = 13,
				rounded = 10,
				bg = "$app.field",
				border = 1,
				border_color = function()
					return if wrong:get() then "$app.danger" else "$border"
				end,
				font = "mono",
				text_size = "$type.13",
			},
			ui.show(function()
				local s = B.session:get()
				return s.message ~= nil and s.message ~= "" and (s.problem ~= "client_id" or wrong:get())
			end, function()
				return ui.text {
					function()
						return B.session:get().message or ""
					end,
					id = "problem",
					live = "assertive",
					wrap = true,
					literal = true,
					w_full = true,
					text_size = "$type.12.5",
					line_height = "$line.18",
					color = "$app.danger",
				}
			end),
			ui.row {
				id = "continue",
				role = "button",
				label = "Continue",
				disabled = function()
					return not ready:get()
				end,
				opacity = function()
					return if ready:get() then 1 else 0.45
				end,
				focusable = true,
				focus_on_press = false,
				w_full = true,
				h = 40,
				mt = 4,
				items = "center",
				justify = "center",
				rounded = 20,
				bg = function()
					return if over:get() and ready:get() then "$app.primary.hover" else "$app.primary"
				end,
				color = "$app.primary.text",
				active = { bg = "$app.primary.pressed", scale = 0.985 },
				on_hover = function(inside)
					over:set(inside)
				end,
				on_click = go,
				on_key = function(e)
					if e.key == "Enter" or e.key == " " then
						go()
						return true
					end
					return nil
				end,
				ui.text { "Continue", text_size = "$type.14", weight = 600 },
			},
		},
	}
end)

local function waiting(name: string, text: string, cancel: boolean): Node
	return ui.column {
		items = "center",
		gap = 8,
		mark(),
		title(name),
		body(function()
			local message = B.session:get().message
			return if message and message ~= "" then message else text
		end, "message"),
		ui.row { h = 44, items = "center", color = "$text.secondary", Spinner { size = 20, label = "Working" } },
		if cancel
			then Button {
				id = "cancel",
				label = "Cancel",
				on_click = function()
					B.send("cancel_sign_in")
				end,
			}
			else nil,
	}
end

local function failed(): Node
	return ui.column {
		items = "center",
		gap = 8,
		mark(),
		title("Spotify can’t be reached"),
		body(function()
			local message = B.session:get().message
			return if message and message ~= "" then message else "Check your internet connection, then try again."
		end, "message"),
		ui.row {
			pt = 18,
			Button {
				id = "try-again",
				tone = "primary",
				label = "Try again",
				on_click = function()
					B.send("sign_in", { client_id = B.session:peek().client_id })
				end,
			},
		},
	}
end

return function(): Node
	return ui.overlay {
		id = "sign-in",
		w_full = true,
		h_full = true,
		bg = "$app.page",
		ui.scroll {
			w_full = true,
			h_full = true,
			ui.presence(function()
				return B.session:get().status
			end, function(status)
				return ui.column {
					w_full = true,
					min_h = "100%",
					px = 32,
					py = 56,
					items = "center",
					justify = "center",
					if status == "signed_out"
						then Form {}
						elseif status == "signing_in" then waiting("Continue in your browser", "Sign in there, then come back here.", true)
						elseif status == "connecting" then waiting("Connecting", "Getting your library.", false)
						elseif status == "failed" then failed()
						else ui.column { items = "center", mark() },
				}
			end, { w_full = true, min_h = "100%", enter = motion.rise(6) }),
		},
		ui.div { absolute = true, left = 0, right = 0, top = 0, h = 50, window_drag = true },
	}
end
