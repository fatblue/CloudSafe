import React, { useState } from 'react';
import { Card, Button, Space, Alert, Typography } from 'antd';
import { GlobalOutlined, StopOutlined, CopyOutlined } from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../../stores/sessionStore';
import { useResultStore } from '../../stores/resultStore';
import type { Turn } from '../../types/session';

const { Text } = Typography;

/**
 * WebViewPanel component.
 *
 * In production (Tauri), this would use @tauri-apps/api/webview/window
 * to create/manage a WebView window and inject JS to scrape conversation content.
 *
 * In browser dev mode, provides a manual fallback to paste captured content.
 */
const WebViewPanel: React.FC = () => {
  const { t } = useTranslation();
  const { currentSessionId } = useSessionStore();
  const { saveCaptureResults } = useResultStore();

  const [capturedText, setCapturedText] = useState('');
  const [capturing, setCapturing] = useState(false);
  const [manualMode, setManualMode] = useState(false);

  const handleCapture = async () => {
    if (!currentSessionId) return;
    setCapturing(true);

    try {
      // In Tauri production mode:
      //   const { getCurrent } = await import('@tauri-apps/api/webview/window');
      //   const webview = getCurrent();
      //   const result = await webview.eval(INJECTION_SCRIPT);
      //   const turns = JSON.parse(result);
      //
      // For browser dev mode, read from manual input:

      if (!manualMode && !capturedText) {
        setManualMode(true);
        setCapturing(false);
        return;
      }

      // Parse captured text into turns
      // Expected format: lines separated by "USER:" and "AI:" markers
      const turns = parseManualInput(capturedText);
      if (turns.length > 0) {
        await saveCaptureResults(currentSessionId, turns);
        setCapturedText('');
        setManualMode(false);
      }
    } catch (err) {
      console.error('Capture failed:', err);
    }

    setCapturing(false);
  };

  const handlePasteCapture = () => {
    setManualMode(true);
  };

  return (
    <Card
      title={
        <Space>
          <GlobalOutlined />
          <Text strong>{t('step.ai')}</Text>
        </Space>
      }
      extra={
        <Space>
          {!manualMode ? (
            <Button
              type="primary"
              onClick={handlePasteCapture}
              icon={<CopyOutlined />}
            >
              Paste AI Conversation
            </Button>
          ) : null}
          <Button
            type="primary"
            danger
            onClick={handleCapture}
            loading={capturing}
            icon={<StopOutlined />}
          >
            {capturing ? t('webview.capturing') : t('webview.capture')}
          </Button>
        </Space>
      }
    >
      {manualMode ? (
        <>
          <Alert
            message="Manual Capture Mode"
            description="Paste the conversation content below. Format as USER: / AI: pairs separated by blank lines."
            type="info"
            showIcon
            style={{ marginBottom: 12 }}
          />
          <textarea
            style={{
              width: '100%',
              height: 200,
              padding: 12,
              borderRadius: 6,
              border: '1px solid #d9d9d9',
              fontFamily: 'monospace',
              fontSize: 13,
            }}
            placeholder={`USER: What is the contract about?\nAI: This contract is about...\n\nUSER: Tell me more\nAI: The key terms are...`}
            value={capturedText}
            onChange={(e) => setCapturedText(e.target.value)}
          />
          <Space style={{ marginTop: 8 }}>
            <Button type="primary" onClick={handleCapture} disabled={!capturedText.trim()}>
              Parse & Save
            </Button>
            <Button onClick={() => setManualMode(false)}>{t('common.cancel')}</Button>
          </Space>
        </>
      ) : (
        <div style={{ textAlign: 'center', padding: 40 }}>
          <Text type="secondary">
            In Tauri mode, this panel opens an embedded WebView for interacting with AI chat
            interfaces. Click "Paste AI Conversation" to manually paste content in dev mode.
          </Text>
        </div>
      )}
    </Card>
  );
};

/**
 * Parse manually pasted conversation text into structured Turn objects.
 * Format: "USER: ..." and "AI: ..." lines separated by blank lines.
 */
function parseManualInput(text: string): Turn[] {
  const turns: Turn[] = [];
  const blocks = text.split(/\n\s*\n/);
  let turnIndex = 0;

  for (const block of blocks) {
    const lines = block.trim().split('\n');
    let userMsg = '';
    let aiMsg = '';

    for (const line of lines) {
      const userMatch = line.match(/^USER:\s*(.*)/i);
      const aiMatch = line.match(/^AI:\s*(.*)/i);

      if (userMatch) {
        userMsg = userMatch[1].trim();
      } else if (aiMatch) {
        aiMsg = aiMatch[1].trim();
      }
    }

    if (userMsg || aiMsg) {
      turns.push({
        turn_index: turnIndex++,
        user_message: userMsg,
        ai_message: aiMsg,
      });
    }
  }

  return turns;
}

export default WebViewPanel;
