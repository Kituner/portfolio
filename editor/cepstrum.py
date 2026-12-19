import argparse
import tempfile
import matplotlib.pyplot as plt
import numpy as np
from math import pi,e,exp
import math
import librosa
import os
from typing import Optional, Tuple
import soundfile as sf
# サンプリングレート


'''
http://speechresearch.fiw-web.net/66.html(cepstrumから波形を戻す)
'''
SR = 16000
size_frame = 512			# 2のべき乗
hamming_window = np.blackman(size_frame)
INF = math.inf
size_shift = SR / 100	# 0.1 秒 (100 msec)
def is_voiced(ratio,max=5):
    return 	0.8 <= ratio and ratio <= max

def _prepare_audio_buffer(wav: np.ndarray) -> Optional[np.ndarray]:
    audio = np.asarray(wav, dtype=np.float32)
    if audio.size == 0:
        return None
    peak = float(np.max(np.abs(audio)))
    if peak > 0:
        audio = audio / peak
    return audio


def _play_with_simpleaudio(audio: np.ndarray, sr: int) -> bool:
    try:
        import simpleaudio as sa
    except Exception:
        return False
    try:
        audio16 = np.clip(audio * 32767.0, -32768, 32767).astype(np.int16)
        play_obj = sa.play_buffer(audio16, 1, 2, int(sr))
        play_obj.wait_done()
        return True
    except Exception as exc:
        print(f"simpleaudio での再生に失敗しました: {exc}")
        return False


def _play_with_winsound(audio: np.ndarray, sr: int) -> bool:
    try:
        import winsound
    except Exception:
        return False
    try:
        with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as tmp:
            tmp_path = tmp.name
        sf.write(tmp_path, audio.astype(np.float32), sr)
        winsound.PlaySound(tmp_path, winsound.SND_FILENAME)
        os.remove(tmp_path)
        return True
    except Exception as exc:
        print(f"winsound での再生に失敗しました: {exc}")
        return False


def _play_audio(wav: np.ndarray, sr: int) -> None:
    audio = _prepare_audio_buffer(wav)
    if audio is None:
        print("再生するデータがありません。")
        return
    if _play_with_simpleaudio(audio, sr):
        return
    if _play_with_winsound(audio, sr):
        return
    print("音声再生が利用できる環境ではありません。simpleaudio のインストールを検討してください。")
def zero_cross(waveform):
	
	zc = 0

	for i in range(len(waveform) - 1):
		if(
			(waveform[i] > 0.0 and waveform[i+1] < 0.0) or
			(waveform[i] < 0.0 and waveform[i+1] > 0.0)
		):
			zc += 1
	
	return zc

def is_peak(a, index):
    if index > 0 and a[index - 1] > a[index]:
        return False

    if index < len(a) - 1 and a[index + 1] > a[index]:
        return False

    return True
def spec(x_frame,hamming_window=np.hamming(size_frame),N=800):
    fft_spec = np.fft.rfft(x_frame * hamming_window)

    fft_log_abs_spec = np.log(np.abs(fft_spec))
    size_target = int(len(fft_log_abs_spec) * (N / (SR/2)))
    fft_log_abs_spec = fft_log_abs_spec[:size_target]
    return fft_log_abs_spec

def cepstrum(fft_spec,n=13):
    '''wav -> cep(n)'''

    log_spectrum = np.log(fft_spec + 1e-12)
    cep = np.fft.fft(log_spectrum).real
    cepstrum = np.zeros_like(cep)
    cepstrum[:n] = cep[:n]
    cepstrum[-n:] = cep[-n:]

    return cepstrum

def cep(x, lifter_bins=13):
    fft_spec = np.fft.fft(x)

    cep = cepstrum(np.abs(fft_spec), n=lifter_bins)

    spec_env = np.zeros_like(cep)
    spec_env[:lifter_bins] = cep[:lifter_bins]
    spec_env[-lifter_bins:] = cep[-lifter_bins:]
    spec_env = np.fft.ifft(spec_env)
    spec_env = np.real(spec_env[: (int(len(fft_spec) / 2) + 1)])
    fft_log_abs_spec = np.log(np.abs(fft_spec[: (int(len(fft_spec) / 2) + 1)]) + 1e-12)
    return spec_env, fft_log_abs_spec

def best_m_id(m: str):
    if m == "a":
        return 100
    elif m == "i":
        return 200
    elif m == "u":
        return 300
    elif m == "e":
        return 400
    elif m == "o":
        return 500
    else:
        return 0
    
def cal_f0_zc(x_frame,cor_frame):   
    peakindices = [i for i in range (len (cor_frame)) if is_peak (cor_frame, i)]


    peakindices = [i for i in peakindices if i != 0]

    max_peak_index = max (peakindices , key=lambda index: cor_frame [index])

    # インデックスに対応する周波数を得る
    # （自分で実装すること）
    f0 = SR / max_peak_index	
    if f0 <= 0 or f0 >= 300:
        return 0,0
    zerocoss = zero_cross(x_frame)    
    return f0,zerocoss


def extract_voice_with_cepstrum(
    wav: np.ndarray,
    sr: int = SR,
    lifter_bins: int = 30,
    mix: float = 1.0,
    frame_size: int = 1024,
    hop_length: Optional[int] = None,
) -> np.ndarray:
    """
    Cepstrum-based voice enhancement using numpy FFT + liftering.
    """
    if wav is None:
        return np.zeros(1, dtype=np.float32)
    x = np.asarray(wav, dtype=np.float32).flatten()
    if x.size == 0:
        return np.zeros(1, dtype=np.float32)
    frame_size = max(256, int(frame_size))
    if hop_length is None:
        hop_length = frame_size // 2
    mix = float(np.clip(mix, 0.0, 1.0))
    lifter_bins = max(1, int(lifter_bins))
    window = np.hanning(frame_size).astype(np.float32)
    window_sq = window ** 2

    output = np.zeros(len(x) + frame_size, dtype=np.float32)
    normalizer = np.zeros(len(x) + frame_size, dtype=np.float32)

    for start in range(0, len(x), hop_length):
        frame = x[start:start + frame_size]
        if frame.shape[0] < frame_size:
            pad = np.zeros(frame_size - frame.shape[0], dtype=np.float32)
            frame = np.concatenate([frame, pad])
        windowed = frame * window
        spec = np.fft.fft(windowed)
        mag = np.abs(spec) + 1e-8
        log_mag = np.log(mag)
        c = cepstrum(mag)
        keep = min(lifter_bins, c.shape[0] // 2)
        liftered = np.zeros_like(c)
        if keep > 0:
            liftered[:keep] = c[:keep]
            liftered[-keep:] = c[-keep:]
        env = np.fft.ifft(liftered).real
        detail = log_mag - env
        enhanced_log = (1.0 - mix) * log_mag + mix * detail
        enhanced_mag = np.exp(enhanced_log)
        enhanced_spec = enhanced_mag * np.exp(1j * np.angle(spec))
        enhanced_frame = np.fft.ifft(enhanced_spec).real.astype(np.float32)
        weighted = enhanced_frame[:frame_size] * window
        end = start + frame_size
        output[start:end] += weighted
        normalizer[start:end] += window_sq

    valid = normalizer > 1.0e-6
    output[valid] /= normalizer[valid]
    output[~valid] = 0.0
    return output[:len(x)]


def _prepare_signal(wav: np.ndarray) -> np.ndarray:
    if wav is None:
        return np.zeros(0, dtype=np.float32)
    x = np.asarray(wav, dtype=np.float32).flatten()
    return x


def _iter_frames(x: np.ndarray, frame_size: int, hop_length: int):
    n = len(x)
    for start in range(0, n, hop_length):
        frame = x[start:start + frame_size]
        if frame.size == 0:
            break
        if frame.size < frame_size:
            frame = np.pad(frame, (0, frame_size - frame.size), mode="constant")
        yield start, frame


def calc_frame_features(
    wav: np.ndarray,
    sr: int = SR,
    frame_size: int = size_frame,
    hop_length: Optional[int] = None,
) -> Tuple[np.ndarray, np.ndarray]:
    x = _prepare_signal(wav)
    if x.size == 0:
        return np.zeros(0, dtype=np.float32), np.zeros(0, dtype=np.float32)
    frame_size = max(32, int(frame_size))
    if hop_length is None:
        hop_length = max(1, int(size_shift))
    hop_length = max(1, int(hop_length))
    dbs = []
    zcrs = []
    for _, frame in _iter_frames(x, frame_size, hop_length):
        rms = np.sqrt(np.mean(frame ** 2) + 1e-12)
        dbs.append(20.0 * np.log10(rms + 1e-12))
        zc = zero_cross(frame)
        zcrs.append((zc * sr) / float(frame_size))
    return np.asarray(dbs, dtype=np.float32), np.asarray(zcrs, dtype=np.float32)


def estimate_base_frequency(wav: np.ndarray, sr: int = SR) -> float:
    x = _prepare_signal(wav)
    if x.size < 2:
        return 0.0
    ac = np.correlate(x, x, "full")
    ac = ac[len(ac) // 2 :]
    peaks = [i for i in range(1, len(ac) - 1) if ac[i - 1] <= ac[i] >= ac[i + 1]]
    peaks = [i for i in peaks if i > 0]
    if not peaks:
        return 0.0
    idx = max(peaks, key=lambda i: ac[i])
    if idx <= 0:
        return 0.0
    f0 = sr / idx
    if not (1.0 <= f0 <= sr / 2):
        return 0.0
    return f0


def remove_noise_by_db(
    wav: np.ndarray,
    sr: int = SR,
    frame_size: int = size_frame,
    hop_length: Optional[int] = None,
    threshold_db: float = -55.0,
) -> Tuple[np.ndarray, np.ndarray]:
    x = _prepare_signal(wav)
    if x.size == 0:
        return np.zeros(0, dtype=np.float32), np.zeros(0, dtype=np.float32)
    frame_size = max(32, int(frame_size))
    if hop_length is None:
        hop_length = max(1, int(size_shift))
    hop_length = max(1, int(hop_length))
    dbs, _ = calc_frame_features(x, sr=sr, frame_size=frame_size, hop_length=hop_length)
    y = np.copy(x)
    for idx, db in enumerate(dbs):
        if not np.isfinite(db) or db < threshold_db:
            start = idx * hop_length
            end = min(len(y), start + frame_size)
            y[start:end] = 0.0
    return y.astype(np.float32), dbs


def remove_noise_by_zcr(
    wav: np.ndarray,
    sr: int = SR,
    frame_size: int = size_frame,
    hop_length: Optional[int] = None,
    ratio_min: float = 0.8,
    ratio_max: float = 5.0,
) -> Tuple[np.ndarray, np.ndarray]:
    x = _prepare_signal(wav)
    if x.size == 0:
        return np.zeros(0, dtype=np.float32), np.zeros(0, dtype=np.float32)
    frame_size = max(32, int(frame_size))
    if hop_length is None:
        hop_length = max(1, int(size_shift))
    hop_length = max(1, int(hop_length))
    _, zcrs = calc_frame_features(x, sr=sr, frame_size=frame_size, hop_length=hop_length)
    base_f0 = estimate_base_frequency(x, sr=sr)
    if base_f0 <= 0:
        base_f0 = 120.0
    y = np.copy(x)
    for idx, zcr in enumerate(zcrs):
        ratio = zcr / (2.0 * base_f0) if base_f0 > 0 else INF
        keep = is_voiced(ratio, max=ratio_max) and ratio >= ratio_min
        if not keep:
            start = idx * hop_length
            end = min(len(y), start + frame_size)
            y[start:end] = 0.0
    return y.astype(np.float32), zcrs

import numpy as np
from typing import Optional, Tuple

def cepstrum_from_amplitude_spectrum(
    amplitude_spectrum: np.ndarray,
    eps: float = 1e-12,
    return_real: bool = False,
) -> np.ndarray:
    """
    定義: cepstrum = F[ log( amplitude_spectrum ) ]
    画像のサンプル(cepstrum.py)に対応: np.fft.fft(np.log(amplitude_spectrum))
    """
    amp = np.asarray(amplitude_spectrum, dtype=np.float64)
    log_spectrum = np.log(amp + eps)
    c = np.fft.fft(log_spectrum)
    return c.real if return_real else c


def cepstrum_from_signal(
    x: np.ndarray,
    window: Optional[np.ndarray] = None,
    eps: float = 1e-12,
    return_real: bool = False,
) -> Tuple[np.ndarray, np.ndarray, np.ndarray]:
    """
    定義どおり:
      X = F[x]
      A = |X|
      C = F[ log(A) ]
    返り値: (C, X, A)
      C: ケプストラム（定義どおり）
      X: xのFFT（位相復元などに使う）
      A: 振幅スペクトル
    """
    x = np.asarray(x, dtype=np.float64).flatten()
    N = len(x)
    if window is not None:
        w = np.asarray(window, dtype=np.float64)
        if len(w) != N:
            raise ValueError("window length must match x length")
        x = x * w

    X = np.fft.fft(x)
    A = np.abs(X)
    C = cepstrum_from_amplitude_spectrum(A, eps=eps, return_real=return_real)
    return C, X, A


def lifter_keep_low_quefrency(
    cepstrum: np.ndarray,
    keep: int,
) -> np.ndarray:
    """
    低ケフレンシ成分だけ残す（周期性があるので先頭keepと末尾keepを残す）
    """
    c = np.asarray(cepstrum)
    N = len(c)
    keep = int(max(1, min(keep, N // 2)))
    out = np.zeros_like(c)
    out[:keep] = c[:keep]
    out[-keep:] = c[-keep:]
    return out


def envelope_log_spectrum_from_cepstrum(cepstrum: np.ndarray) -> np.ndarray:
    """
    定義の逆を使って log振幅スペクトル を得る:
      C = F[logA] なので logA = F^{-1}[C]
    """
    return np.fft.ifft(cepstrum).real


def reconstruct_frame_from_log_envelope(
    log_env: np.ndarray,
    original_phase: np.ndarray,
) -> np.ndarray:
    """
    log包絡 + 元位相 からフレームを復元（スペクトル整形）
    """
    log_env = np.asarray(log_env, dtype=np.float64)
    phase = np.asarray(original_phase, dtype=np.float64)

    mag = np.exp(log_env)  # 包絡の振幅
    Y = mag * np.exp(1j * phase)
    y = np.fft.ifft(Y).real
    return y.astype(np.float32)


def cepstrum_envelope_reconstruct_frame(
    frame: np.ndarray,
    keep: int = 13,
    window: Optional[np.ndarray] = None,
    eps: float = 1e-12,
) -> np.ndarray:
    """
    定義どおりのケプストラムを使って「包絡だけ」のフレームを復元する例。
    """
    C, X, A = cepstrum_from_signal(frame, window=window, eps=eps, return_real=False)

    # 低ケフレンシのみ残す（包絡）
    C_l = lifter_keep_low_quefrency(C, keep=keep)

    # log|X|の包絡を復元: logA_env = F^{-1}[C_l]
    logA_env = envelope_log_spectrum_from_cepstrum(C_l)

    # 位相は元のXから流用
    phase = np.angle(X)

    # 逆FFTして時間波形へ
    y = reconstruct_frame_from_log_envelope(logA_env, phase)
    return y

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Cepstrum study helper")
    parser.add_argument("wav", nargs="?", default="shaba.wav", help="input wav file path")
    parser.add_argument("--practice-dir", default="practice", help="directory used for model building")
    parser.add_argument("--extract-out", default=None, help="path to save voice-extracted wav")
    parser.add_argument("--lifter", type=int, default=30, help="lifter bins for extraction")
    args = parser.parse_args()

    if os.path.isdir(args.practice_dir):
        files = os.listdir(args.practice_dir)
        print(f"practice dir: {args.practice_dir} ({len(files)} files)")

    wav, sr = librosa.load(args.wav, sr=SR)
    print(f"Loaded {args.wav} ({len(wav)} samples, {sr} Hz)")
    frame = wav[:size_frame]
    if frame.shape[0] < size_frame:
        frame = np.pad(frame, (0, size_frame - frame.shape[0]), mode="constant")
    fft_spec = np.fft.fft(frame)
    log_mag = np.log(np.abs(fft_spec) + 1e-8)
    cep_all = np.fft.ifft(log_mag).real
    keep = 13
    cep_lifted = np.zeros_like(cep_all)
    cep_lifted[:keep] = cep_all[:keep]
    cep_lifted[-keep:] = cep_all[-keep:]
    smoothed_log = np.fft.fft(cep_lifted).real
    recon_spec = np.exp(smoothed_log) * np.exp(1j * np.angle(fft_spec))
    recon = np.fft.ifft(recon_spec).real
    enhanced = extract_voice_with_cepstrum(wav, sr=sr, lifter_bins=int(max(1, args.lifter)))
    N = 512
    window = np.hanning(N)

    y_env = cepstrum_envelope_reconstruct_frame(frame, keep=13, window=window)
    
    print("Playing original audio ...")
    _play_audio(wav, sr)
    print("Playing cepstrum-reconstructed envelope ...")
    _play_audio(y_env, sr)
    print("Playing enhanced audio ...")
    _play_audio(enhanced, sr)
    if args.extract_out:
        sf.write(args.extract_out, enhanced.astype(np.float32), sr)
        print(f"Saved voice-extracted audio to {args.extract_out}")
