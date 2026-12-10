"""Transcribe and score Holodeck's voice clips using vr-playground's check.py."""
import _env  # noqa: F401

if __name__ == '__main__':
    import check
    check.SAME.update({'1': 'one', '2': 'two', '3': 'three', '10': 'ten', '11': 'eleven'})
    check.main()
