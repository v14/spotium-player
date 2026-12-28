-- The way in, state by state.

local ID: string = "0123456789abcdef0123456789abcdef"

local function start(session: any): any
	local app: any = mount("test_entry.luau")
	app:set_state("session", session)
	app:frames(40)
	return app
end

local function sent(app: any, name: string): any
	for _, action in app:state("sent") do
		if action.name == name then
			return action.arg or true
		end
	end
	return nil
end

test("Continue waits for a Client ID of 32 hex characters", function()
	local app = start({ status = "signed_out" })
	expect(app:tree("#continue")).to_contain("disabled")
	app:type("#client-id", ID:sub(1, 31))
	app:frames(5)
	expect(app:tree("#continue")).to_contain("disabled")
	app:fill("#client-id", `{ID:sub(1, 31)}g`)
	app:frames(5)
	expect(app:tree("#continue")).to_contain("disabled")
	app:fill("#client-id", ID)
	app:frames(5)
	expect(app:tree("#continue")).never.to_contain("disabled")
	app:click("#continue")
	expect(sent(app, "sign_in").client_id).to_be(ID)
end)

test("the redirect address is copied", function()
	local app = start({ status = "signed_out" })
	app:click("#copy-redirect")
	expect(app:clipboard()).to_be("http://127.0.0.1:8989/login")
end)

test("a wrong Client ID is said at the field, which keeps it", function()
	local app = start({ status = "signed_out", client_id = ID, problem = "client_id", message = "Spotify does not know this Client ID." })
	expect(app:text("#client-id")).to_be(ID)
	expect(app:text("#problem")).to_be("Spotify does not know this Client ID.")
	app:fill("#client-id", ID:sub(1, 31))
	app:frames(5)
	expect(app:has("#problem")).to_be(false)
end)

test("signing in says what to do, and can be cancelled", function()
	local app = start({ status = "signing_in", message = "Sign in in your browser." })
	expect(app:text("#message")).to_be("Sign in in your browser.")
	app:click("#cancel")
	expect(sent(app, "cancel_sign_in")).to_be_truthy()
end)

test("what goes wrong while signing in is said on its screen", function()
	local app = start({ status = "signed_out" })
	app:set_state("notice", { id = "1", text = "Sign-in failed: access denied", tone = "error" })
	app:frames(20)
	expect(app:text("#notice")).to_contain("access denied")
	app:click("#notice")
	app:frames(40)
	expect(app:has("#notice")).to_be(false)
	app:set_state("session", { status = "ready" })
	app:frames(40)
	expect(app:has("#notice")).to_be(false)
end)

test("a failed sign-in says why and tries again with the same ID", function()
	local app = start({ status = "failed", client_id = ID, message = "Spotify did not answer." })
	expect(app:text("#message")).to_be("Spotify did not answer.")
	app:click("#try-again")
	expect(sent(app, "sign_in").client_id).to_be(ID)
end)

test("connecting gives way to the app", function()
	local app = start({ status = "connecting" })
	expect(app:has("#sign-in")).to_be(true)
	expect(app:has("#sidebar")).to_be(false)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:frames(60)
	expect(app:has("#sidebar")).to_be(true)
	expect(app:has("#sign-in")).to_be(false)
	expect(app:error()).to_be_nil()
end)
