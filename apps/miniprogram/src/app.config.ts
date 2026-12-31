export default defineAppConfig({
  pages: [
    'pages/index/index',
    'pages/login/index',
    'pages/about/index',
    'pages/profile/index',
    'pages/privacy/index',
  ],
  subPackages: [
    {
      root: 'subpkg-garden',
      pages: [
        'pages/garden/index',
        'pages/plant/index',
        'pages/rose/index',
        'pages/my/index',
      ],
    },
    // 示波器仍是「即将到来」占位页，提审包不注册该分包（代码保留，
    // 做完再重新注册）；规格见 docs/sdd/miniprogram-ai-copy-cleanup。
  ],
  window: {
    navigationStyle: 'custom',
    backgroundColor: '#0a0b14',
  },
});
