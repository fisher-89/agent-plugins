//! 传输边界（哑管道）：只收发字节——不解析 JSON、不判状态码。
//!
//! 业务函数对 `T: HttpTransport` 泛型传递、不装箱；测试只注入脚本化假实现。

use std::future::Future;

/// 一次 HTTP 请求的哑管道载荷：URL 为生产常量（不经 env 注入 base URL）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// HTTP 方法（`GET` / `POST`）。
    pub method: String,
    /// 完整请求 URL（生产常量）。
    pub url: String,
    /// 请求头 `(name, value)` 对（`Authorization` 头只在请求构造期拼装、不进日志）。
    pub headers: Vec<(String, String)>,
    /// 请求体原始字节（表单 / JSON 均在协议层编码成字节）。
    pub body: Vec<u8>,
}

/// HTTP 响应回执：状态码 + 原始字节；解析与分类归协议层。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP 状态码。
    pub status: u16,
    /// 响应体原始字节。
    pub body: Vec<u8>,
}

/// 网络层错误（连接失败 / 超时等瞬态）：与「HTTP 非 2xx」是两类；不含凭证与请求体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError {
    /// 网络层错误描述（不含凭证、不含请求体）。
    pub message: String,
}

/// 传输缝（哑管道抽象）：只收发字节；真实实现只有 [`crate::ReqwestTransport`] 一处。
pub trait HttpTransport {
    /// 发一次请求并取回状态码与响应体字节。
    fn send(
        &self,
        request: HttpRequest,
    ) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send;
}
