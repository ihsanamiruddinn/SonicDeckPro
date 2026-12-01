//=============================================================================
// sonicdeck_sysvad.cpp
// Minimal SysVAD WaveRT Cyclic Buffer Bridge for SonicDeck Virtual Audio
// Bridges Render Pin (SonicDeck Pro output) -> Capture Pin (Virtual Mic input)
//=============================================================================

#include <ntddk.h>
#include <portcls.h>
#include <ksmedia.h>

#define SONICDECK_POOL_TAG 'kDcS'
#define RING_CAPACITY_BYTES (48000 * 2 * sizeof(float)) // 1.0s @ 48kHz Stereo 32f

class CSonicDeckVirtualWire {
private:
    BYTE*       m_pRingBuffer;
    ULONG       m_WriteOffset;
    ULONG       m_ReadOffset;
    BOOLEAN     m_RenderActive;
    KSPIN_LOCK  m_Lock;

public:
    NTSTATUS Init() {
        KeInitializeSpinLock(&m_Lock);
        m_pRingBuffer = (BYTE*)ExAllocatePool2(
            POOL_FLAG_NON_PAGED,
            RING_CAPACITY_BYTES,
            SONICDECK_POOL_TAG
        );
        if (!m_pRingBuffer) {
            return STATUS_INSUFFICIENT_RESOURCES;
        }
        RtlZeroMemory(m_pRingBuffer, RING_CAPACITY_BYTES);
        m_WriteOffset = 0;
        m_ReadOffset = 0;
        m_RenderActive = FALSE;
        return STATUS_SUCCESS;
    }

    ~CSonicDeckVirtualWire() {
        if (m_pRingBuffer) {
            ExFreePoolWithTag(m_pRingBuffer, SONICDECK_POOL_TAG);
            m_pRingBuffer = nullptr;
        }
    }

    // Called by WaveRT Render Stream (SonicDeck Pro Audio Engine)
    void WriteRenderFrames(_In_reads_bytes_(ByteCount) const BYTE* Source, _In_ ULONG ByteCount) {
        if (!m_pRingBuffer || ByteCount == 0) return;

        KIRQL oldIrql;
        KeAcquireSpinLock(&m_Lock, &oldIrql);

        ULONG bytesToCopy = min(ByteCount, RING_CAPACITY_BYTES);
        ULONG firstChunk = min(bytesToCopy, RING_CAPACITY_BYTES - m_WriteOffset);
        RtlCopyMemory(m_pRingBuffer + m_WriteOffset, Source, firstChunk);

        if (bytesToCopy > firstChunk) {
            RtlCopyMemory(m_pRingBuffer, Source + firstChunk, bytesToCopy - firstChunk);
        }

        m_WriteOffset = (m_WriteOffset + bytesToCopy) % RING_CAPACITY_BYTES;
        m_RenderActive = TRUE;

        KeReleaseSpinLock(&m_Lock, oldIrql);
    }

    // Called by WaveRT Capture Stream (Discord / OBS / Zoom / Games)
    void ReadCaptureFrames(_Out_writes_bytes_(ByteCount) BYTE* Dest, _In_ ULONG ByteCount) {
        if (!m_pRingBuffer || ByteCount == 0) return;

        KIRQL oldIrql;
        KeAcquireSpinLock(&m_Lock, &oldIrql);

        if (!m_RenderActive) {
            RtlZeroMemory(Dest, ByteCount);
            KeReleaseSpinLock(&m_Lock, oldIrql);
            return;
        }

        ULONG bytesToRead = min(ByteCount, RING_CAPACITY_BYTES);
        ULONG firstChunk = min(bytesToRead, RING_CAPACITY_BYTES - m_ReadOffset);
        RtlCopyMemory(Dest, m_pRingBuffer + m_ReadOffset, firstChunk);

        if (bytesToRead > firstChunk) {
            RtlCopyMemory(Dest + firstChunk, m_pRingBuffer, bytesToRead - firstChunk);
        }

        // Clear consumed region to prevent stale echo if render stream pauses
        RtlZeroMemory(m_pRingBuffer + m_ReadOffset, firstChunk);
        m_ReadOffset = (m_ReadOffset + bytesToRead) % RING_CAPACITY_BYTES;

        KeReleaseSpinLock(&m_Lock, oldIrql);
    }
};