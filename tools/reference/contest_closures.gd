# Reference-only invalidation observations; no source rules are edited.
extends SceneTree
const Tests = preload("res://tests/contested_authority_tests.gd")
const Civic = preload("res://tests/regional_institutions_tests.gd")
const Contest = preload("res://scripts/systems/contested_authority.gd")
const Day = preload("res://scripts/systems/contested_authority_day.gd")
func capture(game: TerosGame) -> Dictionary:
	return {"kind":"teros_setting_export","format_version":1,"regional_plan":game.floor.rendering.regional_plan,"regional_graph":game.floor.rendering.regional_graph,"society":game.floor.rendering.society,"setting_history":game.setting_history}.duplicate(true)
func _initialize() -> void:
	call_deferred("run")
func run() -> void:
	var cases := []
	for label in ["current","deadline","expired","sponsor_left","citizen_roster_changed","controller_changed","incumbent_changed","term_expired","constitutional_policy_changed","expired_with_sponsor_left"]:
		var helper=Tests.new()
		var game: TerosGame=helper._refused()
		var c: Dictionary=helper._open(game,70)
		Civic.new()._finish(game,70)
		var state: Dictionary=game.floor.rendering.society
		var graph: Dictionary=game.floor.rendering.regional_graph
		var day := 100 if label=="deadline" else 101 if label.begins_with("expired") else 71
		game.clock.seconds=day*TerosWorldClock.DAY
		if label in ["sponsor_left","expired_with_sponsor_left"]:
			var leave := TerosResidentOrganizations.propose(state,graph,"association_leave",str(c.challenger),str(c.movement),71)
			game.clock.seconds=71*TerosWorldClock.DAY
			var result := TerosResidentOrganizations.commit(game,graph,leave)
			if not result.get("committed",false):push_error("Actual sponsor departure failed");quit(1);return
			game.clock.seconds=day*TerosWorldClock.DAY
		elif label=="citizen_roster_changed":
			var movement: Dictionary=state.organizations.movements[c.movement]
			var removed := ""
			for person in c.electorate:
				if person not in movement.members:removed=str(person);break
			if removed.is_empty():push_error("Missing independent citizen");quit(1);return
			state.people[removed].alive=false
		elif label=="controller_changed":
			TerosRegionalActions._find(graph.sites,str(c.site)).controller=""
		elif label=="incumbent_changed":state.institutions.polities[c.polity].leader_id=c.challenger
		elif label=="term_expired":state.institutions.polities[c.polity].term_end=70
		elif label=="constitutional_policy_changed":
			var economy: Dictionary=state.institutions.polities[c.polity].economy
			economy.contribution_cap=1 if int(economy.contribution_cap)==2 else 2
		state.institutions.autonomous=true
		var before := capture(game)
		Contest.reconcile(game,graph,day)
		var after := capture(game)
		Contest.reconcile(game,graph,day)
		if not TerosOverworldPlan.same_json(after,capture(game)):push_error("Reconciliation duplicated outcome");quit(1);return
		# Restore the same input for a real phase0 scheduler unit.
		game.floor.rendering.society=before.society.duplicate(true)
		game.floor.rendering.regional_graph=before.regional_graph.duplicate(true)
		game.setting_history=before.setting_history.duplicate(true)
		graph=game.floor.rendering.regional_graph
		graph.day_work={"version":17,"day":day,"stage":2,"contest_work":{"version":1,"serial":1,"phase":0,"index":0,"roster":[c.id],"member":0,"step":0}}
		var cursor_before := capture(game)
		var done := Day.process_job(game,graph,day,graph.day_work)
		cases.append({"name":label,"day":day,"before":before,"after":after,"cursor_before":cursor_before,"cursor_after":capture(game),"done":done})
		game=null
	var output := ""
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--output="):output=arg.trim_prefix("--output=")
	if output.is_empty():push_error("Missing output path");quit(1);return
	FileAccess.open(output,FileAccess.WRITE).store_string(JSON.stringify({"format_version":1,"cases":cases}))
	print("CONTEST_CLOSURES_OK cases=",cases.size());quit(0)
