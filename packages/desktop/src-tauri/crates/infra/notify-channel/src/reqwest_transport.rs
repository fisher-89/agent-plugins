//! 唯一真实传输实现：reqwest 薄适配（全 crate 唯一出现 reqwest 类型的地方）。
//!
//! 只把 method / url / headers / body 交给 reqwest 并回状态码 + 响应体字节——
//! 零 JSON 解析、零状态码判定。测试代码 MUST NOT 构造本类型（无 live 开关）。

use std::future::Future;

use crate::transport::{HttpRequest, HttpResponse, HttpTransport, TransportError};

/// 真实 HTTP 传输（reqwest 适配）。
pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    /// 唯一真实传输构造（仅壳侧装配与命令面调用）。
    pub fn new() -> ReqwestTransport {
        ReqwestTransport {
            client: reqwest::Client::new(),
        }
    }
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpTransport for ReqwestTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send {
        let client = self.client.clone();
        async move {
            let method =
                reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|error| {
                    TransportError {
                        message: format!("非法 HTTP 方法：{error}"),
                    }
                })?;
            let mut builder = client.request(method, &request.url);
            for (name, value) in &request.headers {
                builder = builder.header(name, value);
            }
            let response =
                builder
                    .body(request.body)
                    .send()
                    .await
                    .map_err(|error| TransportError {
                        message: format!("网络请求失败：{error}"),
                    })?;
            let status = response.status().as_u16();
            let body = response
                .bytes()
                .await
                .map_err(|error| TransportError {
                    message: format!("读取响应体失败：{error}"),
                })?
                .to_vec();
            Ok(HttpResponse { status, body })
        }
    }
}
