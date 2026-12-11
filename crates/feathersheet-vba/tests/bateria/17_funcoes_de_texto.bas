' Funções de texto do dia a dia.
'@dados A1 = Silva, João Carlos
'@espera B1 = João Carlos
'@espera B2 = Silva
'@espera B3 = 6
'@espera B4 = SILVA, JOÃO CARLOS
'@espera B5 = Silva; João Carlos
'@espera B6 = 3
'@espera B7 = João
'@espera B8 = 42
'@espera B9 = 18
'@espera B10 = solraC
'@espera B11 = 13
Sub Teste()
    Dim nome As String, p As Long, partes() As String
    nome = Range("A1").Value
    p = InStr(nome, ",")
    Range("B1").Value = Trim(Mid(nome, p + 1))
    Range("B2").Value = Left(nome, p - 1)
    Range("B3").Value = p
    Range("B4").Value = UCase(nome)
    Range("B5").Value = Replace(nome, ",", ";")
    partes = Split(Trim(Mid(nome, p + 1)) & " " & Left(nome, p - 1), " ")
    Range("B6").Value = UBound(partes) + 1
    Range("B7").Value = partes(0)
    Range("B8").Value = Format(42, "00000")
    Range("B9").Value = Len(nome)
    Range("B10").Value = StrReverse(Right(nome, 6))
    Range("B11").Value = InStrRev(nome, "C")
End Sub
