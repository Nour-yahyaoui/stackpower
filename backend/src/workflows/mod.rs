use serde_json::Value;

const TOOLS: &[&str] = &[
    "memory.search",
    "data.search_sources",
    "data.read_excel",
    "data.read_document",
    "data.calculate",
    "report.create_markdown",
    "report.create_csv",
    "email.draft",
    "email.send_demo",
    "human.approve",
    "workflow.create",
    "workflow.edit",
];
pub fn validate(workflow: &Value) -> Result<(), String> {
    if workflow
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .is_none()
    {
        return Err("Workflow name is required".into());
    }
    let steps = workflow
        .get("steps")
        .and_then(Value::as_array)
        .ok_or("steps must be an array")?;
    for step in steps {
        let tool = step
            .get("tool")
            .and_then(Value::as_str)
            .ok_or("Each step requires a tool")?;
        if !TOOLS.contains(&tool) {
            return Err(format!("Tool not allowed: {tool}"));
        }
        if step.get("args").is_some_and(|a| !a.is_object()) {
            return Err("Step args must be an object".into());
        }
        if tool == "email.send_demo"
            && step.get("approval_required").and_then(Value::as_bool) != Some(true)
        {
            return Err("Email sending requires explicit approval".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;
    use serde_json::json;

    #[test]
    fn rejects_unknown_tools_and_unapproved_email() {
        assert!(
            validate(&json!({"name":"unsafe","steps":[{"tool":"shell.exec","args":{}}]})).is_err()
        );
        assert!(
            validate(&json!({"name":"unsafe","steps":[{"tool":"email.send_demo","args":{}}]}))
                .is_err()
        );
        assert!(validate(&json!({"name":"safe","steps":[{"tool":"email.send_demo","args":{},"approval_required":true}]})).is_ok());
    }
}
