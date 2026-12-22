declare module '*.toml' {
  const value: Record<string, Record<string, string>>;
  export default value;
}
