' For Each numa faixa: classifica cada valor e conta os altos.
'@dados A1 = 10
'@dados A2 = 75
'@dados A3 = 50
'@dados A4 = 51
'@dados A5 = 99
'@espera B1 = Baixo
'@espera B2 = Alto
'@espera B3 = Baixo
'@espera B4 = Alto
'@espera B5 = Alto
'@espera D1 = 3
Sub Teste()
    Dim c As Range, altos As Integer
    For Each c In Range("A1:A5")
        If c.Value > 50 Then
            c.Offset(0, 1).Value = "Alto"
            c.Interior.Color = RGB(255, 200, 200)
            altos = altos + 1
        Else
            c.Offset(0, 1).Value = "Baixo"
        End If
    Next c
    Range("D1").Value = altos
End Sub
