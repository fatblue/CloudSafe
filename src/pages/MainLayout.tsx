import React, { useEffect, useState } from 'react';
import { Layout, Steps, theme, Button, Space } from 'antd';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../stores/sessionStore';
import { useFileStore } from '../stores/fileStore';
import { useSanitizerStore } from '../stores/sanitizerStore';
import SessionList from '../components/SessionList/SessionList';
import FileBrowser from '../components/FileBrowser/FileBrowser';
import FileBuffer from '../components/FileBuffer/FileBuffer';
import ConversionProgress from '../components/ConversionProgress/ConversionProgress';
import ModelManager from '../components/ModelManager/ModelManager';
import MaskingView from '../components/MaskingView/MaskingView';
import MaskedFileList from '../components/MaskedFileList/MaskedFileList';
import RestoreView from '../components/RestoreView/RestoreView';

const { Sider, Content } = Layout;

const steps = [
  { key: 'files', step: 0 },
  { key: 'convert', step: 1 },
  { key: 'mask', step: 2 },
];

const MainLayout: React.FC = () => {
  const { t } = useTranslation();
  const { token } = theme.useToken();
  const { currentSessionId, fetchSessions } = useSessionStore();
  const { sessionFiles } = useFileStore();
  const { maskedText, hasExistingMask } = useSanitizerStore();
  const [mode, setMode] = useState<'mask' | 'restore'>('mask');

  useEffect(() => {
    fetchSessions();
  }, [fetchSessions]);

  // Determine current step
  const hasFiles = sessionFiles.length > 0;
  const hasConverted = sessionFiles.some((f) => f.conversion_status === 'Done');
  const hasMasked = maskedText !== null;

  let currentStep = 0;
  if (hasFiles && hasConverted) currentStep = 1;
  if (hasMasked) currentStep = 2;

  // Reset to mask mode when switching sessions
  useEffect(() => {
    setMode('mask');
  }, [currentSessionId]);

  return (
    <Layout style={{ minHeight: '100vh' }}>
      <Sider
        width={280}
        style={{
          background: token.colorBgContainer,
          borderRight: `1px solid ${token.colorBorderSecondary}`,
          overflow: 'auto',
        }}
      >
        <SessionList />
      </Sider>
      <Layout>
        <Content style={{ padding: '24px 32px', overflow: 'auto' }}>
          {!currentSessionId ? (
            <div
              style={{
                textAlign: 'center',
                paddingTop: 120,
                color: token.colorTextSecondary,
              }}
            >
              <h2>{t('session.create')}</h2>
              <p>{t('common.empty')}</p>
            </div>
          ) : (
            <>
              {/* Mode toggle — shown when current session has mask data */}
              {(hasExistingMask || hasMasked) && (
                <div style={{ marginBottom: 16 }}>
                  <Space>
                    <Button
                      type={mode === 'mask' ? 'primary' : 'default'}
                      size="small"
                      onClick={() => setMode('mask')}
                    >
                      脱敏处理
                    </Button>
                    <Button
                      type={mode === 'restore' ? 'primary' : 'default'}
                      size="small"
                      onClick={() => setMode('restore')}
                    >
                      还原报告
                    </Button>
                  </Space>
                </div>
              )}

              {/* Pipeline (mask mode) */}
              {mode === 'mask' && (
                <>
                  <Steps
                    current={currentStep}
                    size="small"
                    style={{ marginBottom: 32, maxWidth: 600 }}
                    items={steps.map((s) => ({
                      key: s.key,
                      title: t(`step.${s.key}`),
                    }))}
                  />

                  {currentStep === 0 && (
                    <div>
                      <FileBrowser />
                      <FileBuffer />
                    </div>
                  )}

                  {currentStep >= 0 && hasFiles && (
                    <div style={{ marginTop: 16 }}>
                      <ConversionProgress />
                    </div>
                  )}

                  {currentStep >= 1 && hasConverted && (
                    <div style={{ marginTop: 16 }}>
                      <ModelManager />
                    </div>
                  )}

                  {currentStep >= 1 && hasConverted && (
                    <div style={{ marginTop: 16 }}>
                      <MaskingView />
                    </div>
                  )}

                  {currentStep >= 1 && hasConverted && hasMasked && (
                    <div style={{ marginTop: 16 }}>
                      <MaskedFileList sessionId={currentSessionId} />
                    </div>
                  )}
                </>
              )}

              {/* Restore mode */}
              {mode === 'restore' && (
                <RestoreView sessionId={currentSessionId} />
              )}
            </>
          )}
        </Content>
      </Layout>
    </Layout>
  );
};

export default MainLayout;
