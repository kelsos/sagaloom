// The icon markup the build generates; see the icons plugin in vite.config.ts.
declare module 'virtual:icons' {
  const paths: Record<string, [regular: string, duotone: string]>;
  export default paths;
}
