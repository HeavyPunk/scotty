use rmcp::{model::InitializeRequestParam, service::RunningService, transport::{SseClientTransport, TokioChildProcess}, RoleClient, ServiceExt as _};
use tokio::process::Command;
use crate::config::{self, McpConfig};
pub mod stateless;

pub async fn create_mcp_tools(config: &config::Mcp) -> (Vec<(rmcp::model::Tool, rmcp::service::ServerSink)>, Vec<RunningService<RoleClient, ()>>, Vec<RunningService<RoleClient, InitializeRequestParam>>) {
    let mut tools: Vec<(rmcp::model::Tool, rmcp::service::ServerSink)> = vec![];
    let mut local_handlers = vec![];
    let mut remote_handlers = vec![];
    for config_tool in config {
        match config_tool {
            McpConfig::Remote(remote_config) => {
                // let transport = SseClientTransport::start(remote_config.url.clone()).await.unwrap();
                // let client_info = rmcp::model::ClientInfo {
                //     protocol_version: Default::default(),
                //     capabilities: Default::default(),
                //     client_info: rmcp::model::Implementation {
                //         name: "scotty-client".to_string(),
                //         version: "0.1".to_string(),
                //     }
                // };
                // let service = client_info.serve(transport).await.unwrap();
                // for tool in service.list_all_tools().await.unwrap() {
                //     tools.push((tool, service.clone()));
                // }
                // remote_handlers.push(service);
            },
            McpConfig::Local(local_config) => {
                let mut cmd = Command::new(local_config.command.clone());
                cmd.args(local_config.args.clone());
                let child = TokioChildProcess::new(cmd).unwrap();
                let service = ().serve(child).await.unwrap();
                for tool in service.list_all_tools().await.unwrap() {
                    tools.push((tool, service.clone()));
                }
                local_handlers.push(service);
            },
        };
    }
    return (tools, local_handlers, remote_handlers);
}

