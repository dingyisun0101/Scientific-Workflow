use super::*;

#[test]
fn backend_environment_requires_admission_and_preserves_initial_facts() {
    let context = crate::InitializationContext::new(None, 0, "test", "test");
    let facts = BackendEnvironment {
        implementation: "test implementation".into(),
        devices: vec!["cpu".into()],
        fallback: None,
    };
    assert!(context.record_backend_environment(facts.clone()).is_err());
    let context = context.with_cpu_allocation(Some(CpuAllocation::new(1, std::sync::Arc::new(()))));
    context.record_backend_environment(facts.clone()).unwrap();
    context.record_backend_environment(facts.clone()).unwrap();
    assert_eq!(context.backend_environment(), Some(facts.clone()));
    assert!(
        context
            .record_backend_environment(BackendEnvironment {
                implementation: "changed".into(),
                ..facts
            })
            .is_err()
    );
}
