import {
  BlobNotFoundError,
  get,
  head,
  issueSignedToken,
  presignUrl,
  put,
} from "@vercel/blob";

export const mediaName = /^[a-f0-9-]{36}\.(png|jpg)$/;
export const maxImage = 32 * 1024 * 1024;

export function privateBlobs(token) {
  if (!token) return null;
  return {
    async prepare(pathname, mime, size) {
      const constraints = {
        pathname,
        allowedContentTypes: [mime],
        maximumSizeInBytes: size,
      };
      const signed = await issueSignedToken({
        token,
        ...constraints,
        operations: ["put"],
        validUntil: Date.now() + 600000,
      });
      const { presignedUrl } = await presignUrl(signed, {
        ...constraints,
        access: "private",
        operation: "put",
        addRandomSuffix: false,
        allowOverwrite: false,
      });
      return presignedUrl;
    },
    async info(pathname) {
      try {
        const metadata = await head(pathname, { token });
        if (
          !new URL(metadata.url).hostname.endsWith(
            ".private.blob.vercel-storage.com",
          )
        )
          throw Error("Private store required");
        return metadata;
      } catch (error) {
        if (error instanceof BlobNotFoundError) return null;
        throw error;
      }
    },
    async derivative(pathname, data, contentType) {
      // Only identical content-addressed derivatives may share a key.
      await put(pathname, data, {
        token,
        access: "private",
        contentType,
        addRandomSuffix: false,
        allowOverwrite: true,
      });
    },
    async read(pathname) {
      return (await get(pathname, { token, access: "private" }))?.stream;
    },
  };
}
