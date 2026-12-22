use gpui::TestAppContext;

#[gpui::test]
fn test_returning_ok_passes(_cx: &mut TestAppContext) -> Result<(), String> {
    Ok(())
}

#[gpui::test]
#[should_panic(expected = "test returned an error: \"sync failure\"")]
fn test_returning_err_fails(_cx: &mut TestAppContext) -> Result<(), String> {
    Err("sync failure".into())
}

#[gpui::test]
#[should_panic(expected = "test returned an error: \"async failure\"")]
async fn async_test_returning_err_fails(_cx: &mut TestAppContext) -> Result<(), String> {
    Err("async failure".into())
}
