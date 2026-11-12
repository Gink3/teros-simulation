# Reference-only exporter: never called by the Rust simulation runtime.
extends SceneTree
const Tests = preload("res://tests/contested_authority_tests.gd")
const Civic = preload("res://tests/regional_institutions_tests.gd")
const Contest = preload("res://scripts/systems/contested_authority.gd")
func capture(game: TerosGame) -> Dictionary:
	return {"kind":"teros_setting_export","format_version":1,"regional_plan":game.floor.rendering.regional_plan,"regional_graph":game.floor.rendering.regional_graph,"society":game.floor.rendering.society,"setting_history":game.setting_history}.duplicate(true)
func _initialize() -> void:
	call_deferred("run")
func run() -> void:
	var cases := []
	var choice_cases := []
	for label in ["challenge","declaration_default","declaration_zero","declaration_override","response_default","response_resist","response_concede","withdraw","stale_response_after_declaration","response_declined"]:
		var helper=Tests.new()
		var game: TerosGame=helper._refused()
		var state: Dictionary=game.floor.rendering.society
		var graph: Dictionary=game.floor.rendering.regional_graph
		var day := 70
		var kind := "authority_challenge"
		var bill: Dictionary=helper._bill(game)
		var target := str(bill.id)
		var person := str(bill.initiator_id)
		if label!="challenge":
			var contest: Dictionary=helper._open(game,70)
			if contest.is_empty(): push_error("Missing opening contest");quit(1);return
			Civic.new()._finish(game,70)
			day=71;target=str(contest.id)
			if label.begins_with("declaration"):
				kind="authority_declare"
				for voter in contest.electorate:
					if str(voter)!=str(contest.challenger): person=str(voter);break
			elif label=="withdraw":kind="authority_withdraw";person=str(contest.challenger)
			else:kind="authority_response";person=str(contest.basis.incumbent)
		game.clock.seconds=day*TerosWorldClock.DAY
		state.people[person].weights.organize=100000;state.people[person].weights.associate=100000;state.people[person].weights.wait=0
		state.people[person].weights.authority_challenge=100000;state.people[person].weights.authority_withdraw=100000
		if label in ["declaration_zero","declaration_override"]:
			for side in Contest.SIDES:state.people[person].weights["authority_"+side]=100 if label=="declaration_override" and side=="loyalist" else 0
		if label in ["response_resist","response_concede"]:
			state.people[person].weights.authority_concede=100 if label=="response_concede" else 0
			state.people[person].weights.authority_resist=100 if label=="response_resist" else 0
		if label=="response_declined":state.people[person].weights.organize=0
		if label=="challenge":
			for choice_kind in ["authority_challenge","authority_withdraw"]:
				for override in ["missing",0,-10,37]:
					var actor: Dictionary=state.people[person].duplicate(true)
					actor.weights.erase(choice_kind)
					if not override is String:actor.weights[choice_kind]=override
					var option := {"kind":choice_kind,"pressure":{"challenger":0,"loyalist":1}}
					choice_cases.append({"person":actor,"proposal":option,"base":23,"expected":Contest.choice(actor,option,23)})
		var proposal := Contest.propose(state,graph,kind,person,target,day)
		if label=="stale_response_after_declaration":
			var contest: Dictionary=state.contested_authority.cases[target]
			var other := ""
			for voter in contest.electorate:
				if str(voter)!=person and str(voter)!=str(contest.challenger):other=str(voter);break
			if other.is_empty():push_error("Missing independent voter");quit(1);return
			state.people[other].weights.associate=100000;state.people[other].weights.wait=0
			if not helper._side(game,contest,other,"loyalist",day):push_error("Concurrent declaration failed");quit(1);return
		var before := capture(game)
		var fresh := Contest.propose(state,graph,kind,person,target,day)
		var result := {"skipped":true} if proposal.is_empty() else Contest.commit(game,graph,proposal)
		if label not in ["declaration_zero","stale_response_after_declaration","response_declined"] and not result.get("committed",false):push_error("Expected committed case: "+label);quit(1);return
		cases.append({"name":label,"kind":kind,"person":person,"target":target,"day":day,"before":before,"proposal":proposal,"fresh_proposal":fresh,"result":result,"after":capture(game)})
		game = null
	var output := ""
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--output="):output=arg.trim_prefix("--output=")
	if output.is_empty():push_error("Missing output path");quit(1);return
	FileAccess.open(output,FileAccess.WRITE).store_string(JSON.stringify({"format_version":1,"cases":cases,"choice_cases":choice_cases}))
	print("CONTEST_TRANSACTIONS_OK cases=",cases.size());quit(0)
