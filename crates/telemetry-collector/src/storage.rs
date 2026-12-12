//! Chat object storage backends.
//!
//! Objects are addressed by the relative key stored in `chat_objects.object_path`
//! (for example `"<hash>.json"`). The local backend keeps the historical layout
//! under `COLLECTOR_OBJECT_DIR`; the S3 backend talks to any S3-compatible
//! service, including Aliyun OSS.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use object_store::aws::AmazonS3Builder;
use object_store::local::LocalFileSystem;
use object_store::path::Path as ObjectPath;
use object_store::{ObjectStore, PutPayload};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageConfig {
    Local {
        dir: PathBuf,
    },
    S3 {
        bucket: String,
        endpoint: String,
        region: String,
        access_key_id: String,
        secret_access_key: String,
        prefix: String,
        virtual_hosted_style: bool,
    },
}

impl StorageConfig {
    pub fn from_env() -> Result<Self, String> {
        let kind = env::var("COLLECTOR_OBJECT_STORE").unwrap_or_else(|_| "local".to_string());
        match kind.trim().to_ascii_lowercase().as_str() {
            "" | "local" => Ok(Self::Local {
                dir: PathBuf::from(
                    env::var("COLLECTOR_OBJECT_DIR")
                        .unwrap_or_else(|_| "data/collector/objects".into()),
                ),
            }),
            "s3" | "oss" => {
                let required = |key: &str| {
                    env::var(key)
                        .ok()
                        .map(|v| v.trim().to_string())
                        .filter(|v| !v.is_empty())
                        .ok_or_else(|| {
                            format!("{} is required when COLLECTOR_OBJECT_STORE=s3", key)
                        })
                };
                let virtual_hosted_style = env::var("COLLECTOR_S3_VIRTUAL_HOSTED")
                    .map(|v| {
                        !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "no")
                    })
                    .unwrap_or(true);
                Ok(Self::S3 {
                    bucket: required("COLLECTOR_S3_BUCKET")?,
                    endpoint: required("COLLECTOR_S3_ENDPOINT")?,
                    region: required("COLLECTOR_S3_REGION")?,
                    access_key_id: required("COLLECTOR_S3_ACCESS_KEY_ID")?,
                    secret_access_key: required("COLLECTOR_S3_SECRET_ACCESS_KEY")?,
                    prefix: env::var("COLLECTOR_S3_PREFIX")
                        .unwrap_or_default()
                        .trim()
                        .trim_matches('/')
                        .to_string(),
                    virtual_hosted_style,
                })
            }
            other => Err(format!(
                "COLLECTOR_OBJECT_STORE must be 'local' or 's3', got '{}'",
                other
            )),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Local { dir } => format!("local:{}", dir.display()),
            Self::S3 {
                bucket,
                endpoint,
                prefix,
                ..
            } => format!("s3:{}/{} via {}", bucket, prefix, endpoint),
        }
    }
}

/// Endpoint used for virtual-hosted-style requests: `https://<bucket>.<host>`.
fn virtual_hosted_endpoint(endpoint: &str, bucket: &str) -> String {
    let endpoint = endpoint.trim().trim_end_matches('/');
    let (scheme, host) = match endpoint.split_once("://") {
        Some((scheme, host)) => (scheme, host),
        None => ("https", endpoint),
    };
    if host.starts_with(&format!("{}.", bucket)) {
        format!("{}://{}", scheme, host)
    } else {
        format!("{}://{}.{}", scheme, bucket, host)
    }
}

#[derive(Clone)]
pub struct ObjectStorage {
    inner: Arc<dyn ObjectStore>,
    prefix: String,
}

impl ObjectStorage {
    pub fn open(cfg: &StorageConfig) -> Result<Self, String> {
        match cfg {
            StorageConfig::Local { dir } => {
                fs::create_dir_all(dir)
                    .map_err(|err| format!("create object dir failed: {}", err))?;
                let store = LocalFileSystem::new_with_prefix(dir)
                    .map_err(|err| format!("open object dir failed: {}", err))?;
                Ok(Self {
                    inner: Arc::new(store),
                    prefix: String::new(),
                })
            }
            StorageConfig::S3 {
                bucket,
                endpoint,
                region,
                access_key_id,
                secret_access_key,
                prefix,
                virtual_hosted_style,
            } => {
                let endpoint = if *virtual_hosted_style {
                    virtual_hosted_endpoint(endpoint, bucket)
                } else {
                    endpoint.trim().trim_end_matches('/').to_string()
                };
                let store = AmazonS3Builder::new()
                    .with_bucket_name(bucket)
                    .with_region(region)
                    .with_endpoint(endpoint)
                    .with_access_key_id(access_key_id)
                    .with_secret_access_key(secret_access_key)
                    .with_virtual_hosted_style_request(*virtual_hosted_style)
                    .with_allow_http(true)
                    .build()
                    .map_err(|err| format!("build s3 object store failed: {}", err))?;
                Ok(Self {
                    inner: Arc::new(store),
                    prefix: prefix.clone(),
                })
            }
        }
    }

    fn key(&self, name: &str) -> Result<ObjectPath, String> {
        let name = name.trim_start_matches('/');
        let full = if self.prefix.is_empty() {
            name.to_string()
        } else {
            format!("{}/{}", self.prefix, name)
        };
        ObjectPath::parse(&full).map_err(|err| format!("invalid object key '{}': {}", full, err))
    }

    pub async fn exists(&self, name: &str) -> Result<bool, String> {
        match self.inner.head(&self.key(name)?).await {
            Ok(_) => Ok(true),
            Err(object_store::Error::NotFound { .. }) => Ok(false),
            Err(err) => Err(format!("head object failed: {}", err)),
        }
    }

    pub async fn put(&self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        self.inner
            .put(&self.key(name)?, PutPayload::from(bytes))
            .await
            .map(|_| ())
            .map_err(|err| format!("put object failed: {}", err))
    }

    pub async fn get(&self, name: &str) -> Result<Vec<u8>, String> {
        let result = self
            .inner
            .get(&self.key(name)?)
            .await
            .map_err(|err| format!("get object failed: {}", err))?;
        result
            .bytes()
            .await
            .map(|bytes| bytes.to_vec())
            .map_err(|err| format!("read object body failed: {}", err))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn virtual_hosted_endpoint_prepends_bucket_once() {
        assert_eq!(
            virtual_hosted_endpoint("https://oss-cn-hangzhou-internal.aliyuncs.com/", "b1"),
            "https://b1.oss-cn-hangzhou-internal.aliyuncs.com"
        );
        assert_eq!(
            virtual_hosted_endpoint("https://b1.oss-cn-hangzhou.aliyuncs.com", "b1"),
            "https://b1.oss-cn-hangzhou.aliyuncs.com"
        );
        assert_eq!(
            virtual_hosted_endpoint("oss-cn-hangzhou.aliyuncs.com", "b1"),
            "https://b1.oss-cn-hangzhou.aliyuncs.com"
        );
    }

    #[tokio::test]
    async fn local_storage_roundtrip_keeps_flat_layout() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("now")
            .as_nanos();
        let dir = env::temp_dir().join(format!("collector_storage_{}", suffix));
        let storage =
            ObjectStorage::open(&StorageConfig::Local { dir: dir.clone() }).expect("open local");
        assert!(!storage.exists("abc.json").await.expect("exists"));
        storage
            .put("abc.json", b"{\"ok\":1}".to_vec())
            .await
            .expect("put");
        assert!(storage.exists("abc.json").await.expect("exists"));
        assert_eq!(storage.get("abc.json").await.expect("get"), b"{\"ok\":1}");
        // Historical layout: objects live directly under COLLECTOR_OBJECT_DIR.
        assert!(dir.join("abc.json").is_file());
        let _ = fs::remove_dir_all(dir);
    }
}
