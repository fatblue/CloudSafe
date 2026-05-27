import { ConfigProvider, theme } from 'antd';
import { I18nextProvider } from 'react-i18next';
import i18n from './i18n';
import MainLayout from './pages/MainLayout';
function App() {
  return (
    <I18nextProvider i18n={i18n}>
      <ConfigProvider
        theme={{
          algorithm: theme.defaultAlgorithm,
          token: {
            colorPrimary: '#1677ff',
          },
        }}
      >
        <MainLayout />
      </ConfigProvider>
    </I18nextProvider>
  );
}

export default App;
