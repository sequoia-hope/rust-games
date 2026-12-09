"""Compare Holodeck's voices across moods and other games using vr-playground's compare.py."""
import _env  # noqa: F401

if __name__ == '__main__':
    import compare
    compare.OTHERS.append(compare.GAMES / 'vr-playground' / 'tools' / 'voices' / 'voices')
    compare.main()
