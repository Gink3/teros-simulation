//! Project the first recorded step out of this sector onto its edge.
use crate::util::{array, i, s};
use serde_json::{json, Value};

pub(super) fn project(graph: &Value, site: &Value) -> Vec<Value> {
    let id = s(&site["id"]);
    let mut gates = Vec::new();
    for road in array(&graph["roads"]) {
        let path = array(&road["path"]);
        if i(&road["condition"]) <= 0 || path.len() < 2 {
            continue;
        }
        let to = if road["from"] == id {
            &road["to"]
        } else if road["to"] == id {
            &road["from"]
        } else {
            continue;
        };
        let here = &site["chunk"];
        let next = if path[0] == *here {
            &path[1]
        } else if path.last() == Some(here) {
            &path[path.len() - 2]
        } else {
            continue;
        };
        let mut dx = i(&next[0]) - i(&here[0]);
        let dy = i(&next[1]) - i(&here[1]);
        if dx.abs() > 1 && dx.abs() == i(&graph["chunk_grid"][0]) - 1 {
            dx = -dx.signum();
        }
        if dx.abs().max(dy.abs()) != 1 {
            continue;
        }
        let edge = |delta| match delta {
            -1 => 0,
            1 => 127,
            _ => 64,
        };
        gates.push(json!({"road":road["id"],"to":to,"point":[edge(dx),edge(dy)]}));
    }
    gates
}

#[test]
fn open_links_share_edges_across_date_line() {
    let graph = json!({"chunk_grid":[8,4],"roads":[
        {"from":"a","to":"b","condition":1,"path":[[7,2],[0,2]]},
        {"from":"a","to":"c","condition":0,"path":[[7,2],[7,3]]}
    ]});
    let east = project(&graph, &json!({"id":"a","chunk":[7,2]}));
    assert_eq!(east.len(), 1);
    assert_eq!(east[0]["point"], json!([127,64]));
    let west = project(&graph, &json!({"id":"b","chunk":[0,2]}));
    assert_eq!(west[0]["point"], json!([0,64]));
}
