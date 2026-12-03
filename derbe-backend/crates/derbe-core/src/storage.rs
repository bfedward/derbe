//! Where uploaded files are kept: Hetzner Object Storage in production, the local RustFS
//! container in development, and memory in the integration tests.

use std::{sync::Arc, time::Duration};

use http::Method;
use object_store::{
    Attribute, Attributes, ObjectStore, ObjectStoreExt, PutOptions, PutPayload,
    aws::{AmazonS3, AmazonS3Builder},
    memory::InMemory,
    path::Path,
    signer::Signer,
};
use secrecy::ExposeSecret;
use url::Url;

use crate::configuration::Settings;

#[derive(Clone)]
pub struct MediaStore {
    backend: Backend,
}

#[derive(Clone)]
enum Backend {
    S3(Arc<AmazonS3>),
    Memory(Arc<InMemory>),
}

impl MediaStore {
    pub fn from_settings(settings: &Settings) -> Result<Self, object_store::Error> {
        let s3 = AmazonS3Builder::new()
            .with_endpoint(&settings.s3_endpoint)
            .with_region(&settings.s3_region)
            .with_bucket_name(&settings.s3_bucket)
            .with_access_key_id(settings.s3_access_key.expose_secret())
            .with_secret_access_key(settings.s3_secret_key.expose_secret())
            // Plain HTTP only for the local container. Hetzner is always HTTPS.
            .with_allow_http(settings.s3_endpoint.starts_with("http://"))
            .build()?;
        Ok(Self {
            backend: Backend::S3(Arc::new(s3)),
        })
    }

    /// For tests: nothing leaves the process, and nothing needs a server.
    pub fn in_memory() -> Self {
        Self {
            backend: Backend::Memory(Arc::new(InMemory::new())),
        }
    }

    /// Stores `bytes` at `key`. The content type and disposition are sent back with the
    /// file when it's downloaded, so a browser knows to display it rather than save it.
    pub async fn put(
        &self,
        key: &str,
        bytes: Vec<u8>,
        content_type: &str,
        content_disposition: &str,
    ) -> Result<(), object_store::Error> {
        let mut attributes = Attributes::new();
        attributes.insert(Attribute::ContentType, content_type.to_owned().into());
        attributes.insert(
            Attribute::ContentDisposition,
            content_disposition.to_owned().into(),
        );
        let options = PutOptions {
            attributes,
            ..Default::default()
        };
        self.store()
            .put_opts(&Path::from(key), PutPayload::from(bytes), options)
            .await?;
        Ok(())
    }

    pub async fn get(&self, key: &str) -> Result<Vec<u8>, object_store::Error> {
        let result = self.store().get(&Path::from(key)).await?;
        Ok(result.bytes().await?.to_vec())
    }

    pub async fn delete(&self, key: &str) -> Result<(), object_store::Error> {
        self.store().delete(&Path::from(key)).await
    }

    /// A link that downloads `key` for `expires_in`, without credentials.
    pub async fn signed_url(
        &self,
        key: &str,
        expires_in: Duration,
    ) -> Result<Url, object_store::Error> {
        match &self.backend {
            Backend::S3(s3) => {
                s3.signed_url(Method::GET, &Path::from(key), expires_in)
                    .await
            }
            // Never fetched in tests. It only needs to be a valid URL that names the file.
            Backend::Memory(_) => {
                Ok(Url::parse(&format!("memory://media/{key}")).expect("a valid URL"))
            }
        }
    }

    fn store(&self) -> &dyn ObjectStore {
        match &self.backend {
            Backend::S3(s3) => s3.as_ref(),
            Backend::Memory(memory) => memory.as_ref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MediaStore;

    #[tokio::test]
    async fn stores_reads_back_and_deletes() {
        let store = MediaStore::in_memory();

        store
            .put("test/a.txt", b"hello".to_vec(), "text/plain", "inline")
            .await
            .unwrap();
        assert_eq!(store.get("test/a.txt").await.unwrap(), b"hello");

        store.delete("test/a.txt").await.unwrap();
        assert!(store.get("test/a.txt").await.is_err());
    }
}
